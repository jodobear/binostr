#!/usr/bin/env python3
"""Run unchanged upstream FIPS static chain. No host qdisc changes."""
import argparse
import ipaddress
import json
import math
import os
import random
import shutil
import statistics
import struct
import subprocess
import sys
import time
import tomllib
import uuid
from pathlib import Path

import transport_bench as bench
import transport_sample

NODES = 'abcde'
PORT = 18777


def call(args, **kwargs):
    return subprocess.run([str(v) for v in args], check=True, text=True, **kwargs)


def out(args, **kwargs):
    return call(args, capture_output=True, **kwargs).stdout.strip()


def records(path):
    data = Path(path).read_bytes()
    bench.pcap_totals(path)  # Enforce complete capture and declared layer first.
    endian = '<' if data[:4] in (b'\xd4\xc3\xb2\xa1', b'\x4d\x3c\xb2\xa1') else '>'
    linktype = struct.unpack(endian + 'I', data[20:24])[0]
    if linktype != 1:
        raise ValueError('underlay requires Ethernet capture')
    nanoseconds = data[:4] in (b'\x4d\x3c\xb2\xa1', b'\xa1\xb2\x3c\x4d')
    offset = 24
    while offset < len(data):
        seconds, fraction, length, original = struct.unpack(endian + 'IIII', data[offset:offset + 16])
        payload = data[offset + 16:offset + 16 + length]
        offset += 16 + length
        if len(payload) < 34 or payload[12:14] != b'\x08\x00':
            raise ValueError('unexpected non-IPv4 underlay packet')
        yield (seconds * 10**9 + fraction * (1 if nanoseconds else 1000),
               str(ipaddress.IPv4Address(payload[26:30])), str(ipaddress.IPv4Address(payload[30:34])), original)


def verify_qdisc(value, delay, jitter, loss, rate):
    roots = [q for q in value if q.get('root') and q['kind'] == 'netem']
    if len(roots) != 1:
        raise ValueError('effective root netem missing')
    options = roots[0]['options']
    actual = (options.get('delay', {}).get('delay', 0), options.get('delay', {}).get('jitter', 0),
              options.get('loss-random', {}).get('loss', 0), options.get('rate', {}).get('rate', 0))
    expected = (delay / 1000, jitter / 1000, loss / 100, rate * 1_000_000 / 8)
    if not all(math.isclose(a, b, rel_tol=.001, abs_tol=1e-6) for a, b in zip(actual, expected)):
        raise ValueError(f'effective shaping mismatch: {actual}, expected {expected}')


def pending_transport(text):
    for line in text.splitlines():
        fields = line.split()
        if len(fields) > 3 and any(value.rsplit(':', 1)[-1] == f'{PORT:04X}' for value in fields[1:3]) and fields[3] not in ('06', '0A'):
            return True
    return False


class Chain:
    def __init__(self, args):
        self.args = args
        self.checkout = Path(args.checkout or bench.ROOT).resolve()
        self.nodes = NODES
        self.prevent_shortcuts = True
        self.packet_filter = ['udp', 'port', '2121']
        self.directory = Path(args.campaign).resolve()
        self.directory.mkdir(parents=True, exist_ok=False)
        self.suffix = '-binostr-' + uuid.uuid4().hex[:8]
        self.env = dict(os.environ, FIPS_TEST_IMAGE=args.image, FIPS_CI_NAME_SUFFIX=self.suffix,
                        COMPOSE_PROJECT_NAME='binostr' + self.suffix)
        self.static = self.checkout / 'testing/static'
        self.compose = ['docker', 'compose', '-f', self.static / 'docker-compose.yml', '--profile', 'chain']
        self.names = {node: f'fips-node-{node}{self.suffix}' for node in self.nodes}
        self.ips = {}
        self.npubs = {}
        self.captures = []
        self.interfaces = {}
        self.host_pids = []
        self.sampler = None
        self.sampler_log = None
        self.sampler_name = "binostr-sampler" + self.suffix
        self.input_hashes = {name: bench.digest(bench.ROOT / 'scripts' / name) for name in ('transport_network.py', 'transport_bench.py', 'transport_sample.py', 'transport_capture.py')}
        self.input_hashes['endpoint'] = bench.digest(args.binary)
        self.input_hashes['config'] = bench.digest(bench.CONFIG)

    def exec(self, node, *args):
        return out(['docker', 'exec', self.names[node], *args])

    def upstream(self, script, *args):
        with (self.directory / f'{script}-{time.time_ns()}.log').open('w') as log:
            call(['bash', self.static / 'scripts' / script, *args], env=self.env, stdout=log, stderr=subprocess.STDOUT)

    def record_nodes(self):
        bench.save(self.directory / 'nodes.json', {'run_suffix': self.suffix, 'containers': self.names,
                   'underlay_ipv4': self.ips, 'npubs': self.npubs, 'host_pids': self.host_pids})

    def ping_ready(self):
        for attempt in range(3):
            try:
                self.upstream('ping-test.sh', 'chain')
                return
            except subprocess.CalledProcessError:
                if attempt == 2:
                    raise

    def prepare(self):
        self.record_nodes()
        pin = tomllib.loads(bench.CONFIG.read_text())['external']['fips']['revision']
        if out(['git', '-C', self.checkout, 'rev-parse', 'HEAD']) != pin:
            raise ValueError('FIPS source revision mismatch')
        if out(['git', '-C', self.checkout, 'status', '--porcelain', '--untracked-files=no']):
            raise ValueError('FIPS tracked source/config changed')
        image = json.loads(out(['docker', 'image', 'inspect', self.args.image]))[0]
        if not self.args.image.startswith('sha256:') or image['Id'] != self.args.image:
            raise ValueError('pass immutable prepared FIPS image ID')
        expected_binary = self.checkout / 'target/release/fips'
        actual = out(['docker', 'run', '--rm', '--entrypoint', 'sha256sum', self.args.image, '/usr/local/bin/fips']).split()[0]
        if not expected_binary.is_file() or actual != bench.digest(expected_binary):
            raise ValueError('prepared image binary differs from pinned checkout build')
        metadata = {'source_revision': pin, 'image_id': image['Id'], 'fips_sha256': actual,
                    'capture_buffer_kib': bench.CAPTURE_BUFFER_KIB,
                    'capture_filter': 'udp port 2121; excludes ARP and other underlay services',
                    'binostr_revision': out(['git', '-C', bench.ROOT, 'rev-parse', 'HEAD']), 'binostr_dirty': bool(out(['git', '-C', bench.ROOT, 'status', '--porcelain'])), 'host': bench.host_identity(),
                    'endpoint_sha256': bench.digest(self.args.binary), 'driver_inputs': self.input_hashes, 'suffix': self.suffix,
                    'parameters': vars(self.args), 'proof_limits': ['capture offload configuration unavailable'],
                    'layer': 'sender host-veth ingress, after container netem; one copy per node TX'}
        bench.save(self.directory / 'network.json', metadata)
        seed = tomllib.loads(bench.CONFIG.read_text())['seed']
        self.upstream('generate-configs.sh', 'chain', f'binostr-transport-{seed}')
        generated = self.static / f'generated-configs{self.suffix}'
        shutil.copytree(generated, self.directory / 'generated-configs')
        for line in (generated / 'npubs.env').read_text().splitlines():
            if line.startswith('NPUB_') and '=' in line:
                key, value = line.split('=', 1)
                self.npubs[key[-1].lower()] = value.strip('"\'')
        (self.directory / 'compose.yaml').write_text(out([*self.compose, 'config'], env=self.env))
        call([*self.compose, 'up', '-d', '--pull', 'never', *['chain-' + n for n in self.nodes]], env=self.env)
        self.ping_ready()
        for node in self.nodes:
            self.ips[node] = out(['docker', 'inspect', '-f', '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}', self.names[node]])
            call(['docker', 'cp', self.args.binary, self.names[node] + ':/run/binostr-bench'])
            if self.exec(node, 'sha256sum', '/run/binostr-bench').split()[0] != bench.digest(self.args.binary):
                raise ValueError('endpoint copy mismatch')
        for index, node in enumerate(self.nodes):
            neighbors = [self.ips[self.nodes[j]] for j in (index - 1, index + 1) if 0 <= j < len(self.nodes)]
            self.exec(node, 'iptables', '-N', 'BINOSTR_PEERS')
            for ip in neighbors:
                self.exec(node, 'iptables', '-A', 'BINOSTR_PEERS', '-s', ip, '-j', 'ACCEPT')
            self.exec(node, 'iptables', '-A', 'BINOSTR_PEERS', '-j', 'REJECT')
            self.exec(node, 'iptables', '-I', 'INPUT', '-p', 'udp', '--dport', '2121', '-j', 'BINOSTR_PEERS')
            for tool in ('iptables', 'ip6tables'):
                self.exec(node, tool, '-I', 'INPUT', '-i', 'eth0', '-p', 'tcp', '--dport', str(PORT), '-j', 'REJECT')
        if self.args.delay_ms or self.args.loss:
            self.upstream('netem.sh', 'chain', 'apply', '--delay', f'{self.args.delay_ms:g}', '--jitter', f'{self.args.jitter_ms:g}', '--loss', f'{self.args.loss:g}')
        else:
            self.upstream('netem.sh', 'chain', 'remove')
        qdiscs = {}
        for node in self.nodes:
            if self.args.rate_mbit:
                params = ['delay', f'{self.args.delay_ms}ms', f'{self.args.jitter_ms}ms'] if self.args.delay_ms else []
                if self.args.loss:
                    params += ['loss', f'{self.args.loss}%']
                self.exec(node, 'tc', 'qdisc', 'replace', 'dev', 'eth0', 'root', 'netem', *params, 'rate', f'{self.args.rate_mbit}mbit')
            qdiscs[node] = json.loads(self.exec(node, 'tc', '-j', '-s', 'qdisc', 'show', 'dev', 'eth0'))
            if any((self.args.delay_ms, self.args.jitter_ms, self.args.loss, self.args.rate_mbit)):
                verify_qdisc(qdiscs[node], self.args.delay_ms, self.args.jitter_ms, self.args.loss, self.args.rate_mbit)
        bench.save(self.directory / 'qdisc-before.json', qdiscs)
        if self.args.rate_mbit:
            probe = json.loads(self.exec('a', 'iperf3', '-c', self.ips['b'], '-t', '4', '-J'))
            bench.save(self.directory / 'bandwidth-probe.json', probe)
            observed = probe['end']['sum_received']['bits_per_second'] / 1_000_000
            if not .2 * self.args.rate_mbit <= observed <= 1.25 * self.args.rate_mbit:
                raise ValueError(f'bandwidth cap probe outside declared range: {observed:g} Mbit/s')
        self.ping_ready()
        destination = self.npubs['e'] + '.fips'
        resolved = self.exec('a', 'getent', 'ahostsv6', destination).split()[0]
        relay_log = (self.directory / 'path-relay.stderr').open('w')
        probe_log = (self.directory / 'path-client.stderr').open('w')
        relay = subprocess.Popen(['docker', 'exec', self.names['e'], '/run/binostr-bench', 'relay', f'[{resolved}]:{PORT}', 'json', 'off'], stdout=subprocess.PIPE, stderr=relay_log, text=True)
        probe = None
        paused = False
        try:
            bench.read_ready(relay, self.args.timeout)
            probe = subprocess.Popen(['docker', 'exec', '-i', self.names['a'], '/run/binostr-bench', 'path_probe', f'ws://{destination}:{PORT}/'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=probe_log, text=True)
            ready = bench.read_ready(probe, self.args.timeout)
            call(['docker', 'pause', self.names['b']], stdout=subprocess.DEVNULL)
            paused = True
            probe.communicate(input='x', timeout=10)
            probe_log.flush()
            error = (self.directory / 'path-client.stderr').read_text()
            if probe.returncode == 0 or 'Elapsed(())' not in error:
                raise ValueError('established WebSocket did not fail as expected after route cut: ' + error)
            bench.save(self.directory / 'route-cut.json', {'established': ready, 'paused_node': 'b', 'exit_code': probe.returncode, 'error': error})
        finally:
            if paused:
                call(['docker', 'unpause', self.names['b']], stdout=subprocess.DEVNULL)
            bench.stop(probe)
            bench.stop(relay)
            relay_log.close()
            probe_log.close()
            for node in ('a', 'e'):
                code = "import glob,os,signal; [os.kill(int(p.split('/')[2]),signal.SIGTERM) for p in glob.glob('/proc/[0-9]*/comm') if open(p).read().strip()=='binostr-bench']"
                self.exec(node, 'python3', '-c', code)
        self.ping_ready()
        for node in self.nodes:
            (self.directory / f'node-{node}-route.txt').write_text(self.exec(node, 'ip', '-6', 'route') + '\n' + self.exec(node, 'fipsctl', 'show', 'peers'))

        self.start_sampler()

    def metric_command(self):
        return ['docker', 'run', '--rm', '--pid', 'host', '--network', 'host', '--cap-add', 'SYS_PTRACE', '--cap-add', 'NET_RAW',
                '-v', f'{self.directory}:/out', '-v', f'{bench.ROOT / "scripts/transport_sample.py"}:/transport_sample.py:ro',
                '-v', f'{bench.ROOT / "scripts/transport_capture.py"}:/transport_capture.py:ro',
                '--entrypoint', 'python3', '--name', self.sampler_name,
                self.args.image, '-u', '/transport_sample.py', '--namespace-pids', *[str(pid) for pid in self.host_pids]]

    def snapshot(self):
        command = ['docker', 'exec', self.sampler_name, 'python3', '/transport_sample.py', '--namespace-pids', *[str(pid) for pid in self.host_pids], '--once']
        rows = [json.loads(line) for line in out(command, timeout=15).splitlines()]
        return next(row for row in rows if row['kind'] == 'sample')

    def start_sampler(self):
        self.host_pids = [int(out(['docker', 'inspect', '--format', '{{.State.Pid}}', self.names[n]])) for n in self.nodes]
        self.record_nodes()
        self.sampler_log = (self.directory / 'memory.jsonl').open('w')
        self.sampler = subprocess.Popen(self.metric_command(), stdout=self.sampler_log, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 10
        while not (self.directory / 'memory.jsonl').stat().st_size:
            if self.sampler.poll() is not None or time.monotonic() > deadline:
                raise ValueError('process sampler readiness failed')
            time.sleep(.02)

    def stop_sampler(self):
        if self.sampler:
            subprocess.run(['docker', 'kill', '--signal', 'SIGTERM', self.sampler_name], capture_output=True)
            try:
                self.sampler.wait(timeout=10)
            except subprocess.TimeoutExpired:
                subprocess.run(['docker', 'rm', '-f', self.sampler_name], capture_output=True)
                bench.stop(self.sampler)
            self.sampler_log.close()
            self.sampler = None
            samples = transport_sample.read_samples([self.directory / 'memory.jsonl'])
            for path in self.directory.glob('*/result.json'):
                row = json.loads(path.read_text())
                if 'start_monotonic_ns' in row:
                    row['memory_sampling'] = transport_sample.totals([], row['start_monotonic_ns'], row['end_monotonic_ns'], samples=samples)
                    bench.save(path, row)

    def capture(self, directory):
        self.captures = []
        for node in self.nodes:
            if node not in self.interfaces:
                index = self.exec(node, 'cat', '/sys/class/net/eth0/iflink')
                code = "import socket; print(socket.if_indextoname(" + index + "))"
                self.interfaces[node] = out(['docker', 'exec', self.sampler_name, 'python3', '-c', code])
                bench.save(self.directory / 'capture-interfaces.json', self.interfaces)
            interface = self.interfaces[node]
            log = (directory / f'{node}.stderr').open('w')
            process = subprocess.Popen(['docker', 'exec', '-i', self.sampler_name, 'python3', '/transport_capture.py',
                                        f'/out/{directory.name}/{node}.resources.json', 'tcpdump',
                                        '--immediate-mode', '-B', str(bench.CAPTURE_BUFFER_KIB), '-n', '-U', '-Q', 'in', '-i', interface, '-s', '0', '-w', f'/out/{directory.name}/{node}.pcap', *self.packet_filter],
                                       stdin=subprocess.PIPE, stderr=log, stdout=subprocess.DEVNULL, text=True)
            self.captures.append((process, log, node))
            deadline = time.monotonic() + 10
            while 'listening on' not in (directory / f'{node}.stderr').read_text():
                if process.poll() is not None or time.monotonic() > deadline:
                    raise ValueError('host-veth capture unavailable')
                time.sleep(.02)

    def stop_captures(self):
        errors = []
        for process, log, node in self.captures:
            try:
                process.communicate(input='x', timeout=15)
                if process.returncode:
                    errors.append(node)
            except subprocess.TimeoutExpired:
                bench.stop(process)
                errors.append(node)
            log.close()
        self.captures = []
        if errors:
            raise ValueError('capture shutdown timeout: ' + ','.join(errors))

    def endpoint(self, hop):
        target = '127.0.0.1' if hop == 0 else self.npubs[self.nodes[hop]] + '.fips'
        resolved = target if hop == 0 else self.exec('a', 'getent', 'ahostsv6', target).split()[0]
        bind = f'127.0.0.1:{PORT}' if hop == 0 else f'[{resolved}]:{PORT}'
        return target, resolved, bind

    def cell(self, hop, codec, mode, repetition, scenario):
        node = self.nodes[hop]
        directory = self.directory / f'{repetition:02}-{hop}-{scenario.replace(":", "-")}-{codec}-{mode}'
        directory.mkdir()
        result = {'hops': hop, 'codec': codec, 'compression': mode, 'scenario': scenario, 'repetition': repetition, 'evidence': 'measured', 'outcome': 'failed'}
        relay = None
        try:
            target, resolved, bind = self.endpoint(hop)
            result['resolved'] = resolved
            with (directory / 'relay.stderr').open('w') as log:
                relay = subprocess.Popen(['docker', 'exec', self.names[node], '/run/binostr-bench', 'relay', bind, codec, mode, scenario, str(self.args.count)], stdout=subprocess.PIPE, stderr=log, text=True)
                bench.read_ready(relay, self.args.timeout)
                if self.prevent_shortcuts:
                    shortcut = subprocess.run(['docker', 'exec', self.names['a'], 'nc', '-z', '-w', '1', self.ips[node], str(PORT)], capture_output=True)
                    if shortcut.returncode == 0:
                        raise ValueError('Docker IPv4 shortcut reachable')
                self.capture(directory)
                time.sleep(self.args.idle_seconds)
                client_log = (directory / 'client.stderr').open('w')
                client_process = subprocess.Popen(['docker', 'exec', '-i', '-e', 'BINOSTR_START_BARRIER=1', self.names['a'], '/run/binostr-bench', 'client', f'ws://{target}:{PORT}/', codec, mode, str(self.args.count), scenario], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=client_log, text=True)
                try:
                    bench.read_ready(client_process, self.args.timeout)
                    before = self.snapshot()
                    start = before['wall_ns']
                    client, _ = client_process.communicate(input='x', timeout=self.args.timeout)
                    tail, _ = relay.communicate(timeout=self.args.timeout)
                    deadline = time.monotonic() + 30
                    while True:
                        states = {n: self.exec(n, 'cat', '/proc/net/tcp', '/proc/net/tcp6') for n in set(('a', node))}
                        if not any(pending_transport(text) for text in states.values()):
                            break
                        if time.monotonic() >= deadline:
                            raise TimeoutError('TCP teardown did not settle; idle window invalid')
                        time.sleep(.05)
                    bench.save(directory / 'tcp-teardown.json', states)
                    after = self.snapshot()
                    end = after['wall_ns']
                    if client_process.returncode or relay.returncode:
                        raise ValueError('endpoint failed; see stderr')
                finally:
                    bench.stop(client_process)
                    client_log.close()
                result.update(client=json.loads(client), relay=json.loads(tail), process_before=before, process_after=after,
                              start_monotonic_ns=before['timestamp_ns'], end_monotonic_ns=after['timestamp_ns'])
                bench.verify_compression([result['client']['traffic'], result['relay']['traffic']], mode)
                a, b = result['client']['traffic'], result['relay']['traffic']
                if a['tx']['bytes'] != b['rx']['bytes'] or b['tx']['bytes'] != a['rx']['bytes']:
                    raise ValueError('endpoint TX/RX totals disagree')
                result['tcp_stream_bytes'] = a['tx']['bytes'] + b['tx']['bytes']
                if abs((end - start) - (after['timestamp_ns'] - before['timestamp_ns'])) > 10_000_000:
                    raise ValueError('wall/monotonic clock step invalidates capture window')
                if result['client'].get('expected_store') != result['relay'].get('store'):
                    raise ValueError('final relay store oracle mismatch')
                if result['client']['outcome'] == 'pending_store_oracle':
                    result['client']['outcome'] = 'success'
                    result['client']['store_oracle'] = 'relay post-transport sorted ID count/SHA-256'
                expected_peer = f'[{resolved}]:{PORT}' if ':' in resolved else f'{resolved}:{PORT}'
                if hop and result['client']['traffic']['peer_addr'] != expected_peer:
                    raise ValueError('actual TCP peer differs from declared endpoint address')
                duration = (end - start) / 1e9
                time.sleep(duration)
                self.stop_captures()
                edges = {}
                address_node = {ip: n for n, ip in self.ips.items()}
                windows = {'gross': (start, end), 'idle_before': (start - (end - start), start), 'idle_after': (end, end + (end - start))}
                if duration > self.args.idle_seconds:
                    result['idle_unavailable_reason'] = 'case longer than pre-capture idle window'
                    del windows['idle_before']
                for sender in self.nodes:
                    text = (directory / f'{sender}.stderr').read_text()
                    if '0 packets dropped by kernel' not in text:
                        raise ValueError('capture dropped packets')
                    for timestamp, src, dst, size in records(directory / f'{sender}.pcap'):
                        if src != self.ips[sender] or dst not in address_node:
                            raise ValueError('unexpected underlay peer/address')
                        receiver = address_node[dst]
                        if abs(self.nodes.index(sender) - self.nodes.index(receiver)) != 1:
                            raise ValueError('non-neighbor shortcut observed')
                        edge = f'{sender}->{receiver}'
                        for window, (low, high) in windows.items():
                            if low <= timestamp < high:
                                value = edges.setdefault(window, {}).setdefault(edge, {'bytes': 0, 'packets': 0})
                                value['bytes'] += size
                                value['packets'] += 1
                totals = {w: sum(v['bytes'] for v in edges.get(w, {}).values()) for w in windows}
                path = {f'{self.nodes[i]}->{self.nodes[i+1]}' for i in range(hop)} | {f'{self.nodes[i+1]}->{self.nodes[i]}' for i in range(hop)}
                path_bytes = sum(v['bytes'] for e, v in edges.get('gross', {}).items() if e in path)
                if result['client']['outcome'] != 'success':
                    raise ValueError('endpoint workload did not succeed')
                result.update(outcome='success', edges=edges, whole_mesh_bytes=totals,
                              selected_path_bytes=path_bytes, measurement_seconds=duration,
                              estimated_incremental_mesh_bytes=totals['gross'] - (totals['idle_before'] + totals['idle_after']) / 2 if 'idle_before' in totals else None,
                              accounting='unique directed TX, post-qdisc host-veth ingress; gross includes idle mesh traffic')
                result['idle_half_difference_bytes'] = abs(totals['idle_before'] - totals['idle_after']) / 2 if 'idle_before' in totals else None
                after_pid = {p['pid']: p for p in after['processes']}
                names = {before['namespace_owners'][str(pid)]: node for node, pid in zip(self.nodes, self.host_pids)}
                daemons = [p for p in before['processes'] if p['role'] == 'fips']
                result['daemon_cpu_ns'] = {names[p['namespace']]: {
                    'user': (after_pid[p['pid']]['user_ticks'] - p['user_ticks']) * 10**9 // after['clock_ticks'],
                    'system': (after_pid[p['pid']]['system_ticks'] - p['system_ticks']) * 10**9 // after['clock_ticks']} for p in daemons}
                result['cpu_resolution_ns'] = 10**9 // after['clock_ticks']
                result['counter_read_skew_ns'] = max(before['timestamp_ns'] - before['read_begin_ns'], after['timestamp_ns'] - after['read_begin_ns'])

        except KeyboardInterrupt:
            result.update(outcome='unavailable', error='interrupted; partial artifacts retained')
            raise
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError, TimeoutError) as error:
            result['outcome'] = 'failed'
            result['error'] = str(error)
        finally:
            try:
                self.stop_captures()
            except (OSError, ValueError, subprocess.SubprocessError) as error:
                result['capture_cleanup_error'] = str(error)
                result['outcome'] = 'failed'
            bench.stop(relay)
            for endpoint in set(('a', node)):
                code = "import glob,os,signal; [os.kill(int(p.split('/')[2]),signal.SIGTERM) for p in glob.glob('/proc/[0-9]*/comm') if open(p).read().strip()=='binostr-bench']"
                try:
                    self.exec(endpoint, 'python3', '-c', code)
                except (OSError, subprocess.SubprocessError) as error:
                    result['endpoint_cleanup_error'] = str(error)
                    result['outcome'] = 'failed'
            bench.save(directory / 'result.json', result)
        print(hop, codec, mode, result['outcome'], result.get('error', ''), flush=True)
        return result

    def cleanup(self):
        errors = []
        try:
            self.stop_sampler()
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            errors.append(str(error))
        try:
            self.stop_captures()
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            errors.append(str(error))
        if self.ips:
            try:
                bench.save(self.directory / 'qdisc-after.json', {n: json.loads(self.exec(n, 'tc', '-j', '-s', 'qdisc', 'show', 'dev', 'eth0')) for n in self.nodes})
            except (OSError, ValueError, subprocess.SubprocessError) as error:
                errors.append(str(error))
        result = subprocess.run([str(v) for v in [*self.compose, 'down', '--remove-orphans']], env=self.env, capture_output=True, text=True)
        if result.returncode:
            errors.append(result.stderr)
        bench.save(self.directory / 'cleanup.json', {'errors': errors})
        if errors:
            raise ValueError('run-owned cleanup incomplete; see cleanup.json')


class Direct(Chain):
    def __init__(self, args):
        super().__init__(args)
        self.nodes = 'ab'
        self.names = {n: 'binostr-direct-' + n + self.suffix for n in self.nodes}
        self.network = 'binostr-direct' + self.suffix
        self.prevent_shortcuts = False
        self.packet_filter = ['tcp', 'port', str(PORT)]
        self.created = False
        self.started = []

    def prepare(self):
        self.record_nodes()
        image = out(['docker', 'image', 'inspect', self.args.image, '--format', '{{.Id}}'])
        if image != self.args.image or not image.startswith('sha256:'):
            raise ValueError('direct topology requires immutable tooling image')
        bench.save(self.directory / 'network.json', {'network': 'constrained_direct', 'image': image,
                    'capture_buffer_kib': bench.CAPTURE_BUFFER_KIB,
                    'capture_filter': 'tcp port 18777; excludes ARP and unrelated traffic',
                    'binostr_revision': out(['git', '-C', bench.ROOT, 'rev-parse', 'HEAD']), 'binostr_dirty': bool(out(['git', '-C', bench.ROOT, 'status', '--porcelain'])), 'host': bench.host_identity(),
                    'endpoint_sha256': bench.digest(self.args.binary), 'driver_inputs': self.input_hashes, 'parameters': vars(self.args),
                    'layer': 'post-qdisc host-veth ingress, one sender TX copy', 'fips': 'not used'})
        out(['docker', 'network', 'create', self.network])
        self.created = True
        qdiscs = {}
        for node in self.nodes:
            out(['docker', 'run', '-d', '--name', self.names[node], '--network', self.network,
                 '--cap-add', 'NET_ADMIN', '--entrypoint', 'python3', self.args.image, '-c', 'import time; time.sleep(86400)'])
            self.started.append(self.names[node])
            self.ips[node] = out(['docker', 'inspect', '-f', '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}', self.names[node]])
            call(['docker', 'cp', self.args.binary, self.names[node] + ':/run/binostr-bench'])
            params = ['delay', f'{self.args.delay_ms}ms', f'{self.args.jitter_ms}ms'] if self.args.delay_ms else []
            if self.args.loss:
                params += ['loss', f'{self.args.loss}%']
            if self.args.rate_mbit:
                params += ['rate', f'{self.args.rate_mbit}mbit']
            if params:
                self.exec(node, 'tc', 'qdisc', 'replace', 'dev', 'eth0', 'root', 'netem', *params)
            qdiscs[node] = json.loads(self.exec(node, 'tc', '-j', '-s', 'qdisc', 'show', 'dev', 'eth0'))
            if params:
                verify_qdisc(qdiscs[node], self.args.delay_ms, self.args.jitter_ms, self.args.loss, self.args.rate_mbit)
        bench.save(self.directory / 'qdisc-before.json', qdiscs)
        for a, b in [('a', 'b'), ('b', 'a')]:
            (self.directory / f'ping-{a}-{b}.txt').write_text(self.exec(a, 'ping', '-c', '3', '-W', '3', self.ips[b]))
        if self.args.rate_mbit:
            self.exec('b', 'iperf3', '-s', '-D')
            probe = json.loads(self.exec('a', 'iperf3', '-c', self.ips['b'], '-t', '4', '-J'))
            bench.save(self.directory / 'bandwidth-probe.json', probe)
            observed = probe['end']['sum_received']['bits_per_second'] / 1_000_000
            if not .2 * self.args.rate_mbit <= observed <= 1.25 * self.args.rate_mbit:
                raise ValueError('direct bandwidth-cap probe failed')

        self.start_sampler()

    def endpoint(self, hop):
        ip = self.ips['b']
        return ip, ip, f'{ip}:{PORT}'

    def cell(self, hop, codec, mode, repetition, scenario):
        result = super().cell(hop, codec, mode, repetition, scenario)
        result['network'] = 'constrained_direct'
        result['fips_hops'] = 0
        result['direct_links'] = result.pop('hops')
        if 'whole_mesh_bytes' in result:
            result['link_bytes'] = result.pop('whole_mesh_bytes')
            result['estimated_incremental_bytes'] = result.pop('estimated_incremental_mesh_bytes')
        directory = self.directory / f'{repetition:02}-{hop}-{scenario.replace(":", "-")}-{codec}-{mode}'
        bench.save(directory / 'result.json', result)
        return result

    def cleanup(self):
        errors = []
        try:
            self.stop_sampler()
            self.stop_captures()
            if self.started:
                bench.save(self.directory / 'qdisc-after.json', {n: json.loads(self.exec(n, 'tc', '-j', '-s', 'qdisc', 'show', 'dev', 'eth0')) for n in self.nodes})
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            errors.append(str(error))
        finally:
            if self.started:
                result = subprocess.run(['docker', 'rm', '-f', *self.started], capture_output=True, text=True)
                if result.returncode:
                    errors.append(result.stderr)
            if self.created:
                result = subprocess.run(['docker', 'network', 'rm', self.network], capture_output=True, text=True)
                if result.returncode:
                    errors.append(result.stderr)
            bench.save(self.directory / 'cleanup.json', {'errors': errors})
        if errors:
            raise ValueError('run-owned cleanup incomplete; see cleanup.json')


def network_report(directory):
    rows = [json.loads(p.read_text()) for p in sorted(directory.glob('*/result.json'))]
    recorded = {(r.get('hops', r.get('direct_links')), r['codec'], r['compression'], r.get('repetition', 0), r['scenario']) for r in rows}
    schedule = directory / 'schedule.json'
    expected = {tuple(cell) for cell in json.loads(schedule.read_text())} if schedule.exists() else recorded
    groups = {}
    identities = {}
    for row in rows:
        key = (row.get('hops', row.get('direct_links')), row['scenario'], row['codec'], row['compression'])
        groups.setdefault(key, []).append(row)
        if row['outcome'] == 'success':
            identity_key = key[:2]
            identity = row['client']['corpus_id_sha256']
            if identity_key in identities and identities[identity_key] != identity:
                raise ValueError('network paired workload differs')
            identities[identity_key] = identity
    summaries = []
    for key, runs in sorted(groups.items()):
        good = [r for r in runs if r['outcome'] == 'success']
        points = [r.get('whole_mesh_bytes', r.get('link_bytes'))['gross'] for r in good]
        entry = dict(zip(('hops_or_direct_links', 'scenario', 'codec', 'compression'), key))
        entry.update(runs=len(runs), failed=len(runs) - len(good), successful_blocks=sorted(r['repetition'] for r in good),
                     corpus_id_sha256=good[0]['client']['corpus_id_sha256'] if good else None,
                     aggregate_tx_bytes={'points': points, 'median': statistics.median(points), 'min': min(points), 'max': max(points)} if points else None)
        summaries.append(entry)
    by_key = {(r['hops_or_direct_links'], r['scenario'], r['codec'], r['compression']): r for r in summaries}
    for row in summaries:
        if row['hops_or_direct_links'] == 0:
            row['comparison_unavailable_reason'] = 'zero-hop mesh capture contains background traffic; local TCP counters separate'
            continue
        scenario = row['scenario']
        key = (row['hops_or_direct_links'], scenario.replace(':raw', ':hex'), row['codec'] if scenario.endswith(':raw') else 'json', row['compression'])
        baseline = by_key.get(key)
        if baseline and row['aggregate_tx_bytes'] and baseline['aggregate_tx_bytes'] and baseline['aggregate_tx_bytes']['median'] and bench.matching_pair(row, baseline):
            row['comparison'] = {'baseline': list(key), 'aggregate_tx_savings_percent': 100 * (1 - row['aggregate_tx_bytes']['median'] / baseline['aggregate_tx_bytes']['median'])}
    data = {'cells': len(rows), 'expected_cells': len(expected), 'missing_cells': sorted(expected - recorded),
            'coverage_complete': recorded == expected and len(rows) == len(recorded),
            'successful': sum(r['outcome'] == 'success' for r in rows), 'rows': summaries,
            'publication_complete': False, 'scope': 'measured finite transport in Docker/netem; emulated network; gross TX includes idle mesh'}
    bench.save(directory / 'summary.json', data)
    lines = ['# Network transport comparison', '', data['scope'], '',
             f"Declared {data['expected_cells']}. Recorded {data['cells']}; successful {data['successful']}; missing {len(data['missing_cells'])}. Raw per-edge packets, idle windows, CPU/RSS, tails and oracle evidence retained per cell.", '',
             '| Hops or direct links | Case | Codec | PMD | Aggregate TX median [min, max] | Savings % |', '|---:|---|---|---|---:|---:|']
    for row in summaries:
        value = row['aggregate_tx_bytes']
        amount = f'{value["median"]:g} [{value["min"]}, {value["max"]}]' if value else 'unavailable'
        savings = row.get('comparison', {}).get('aggregate_tx_savings_percent')
        savings = f'{savings:.1f}' if savings is not None else 'unavailable'
        lines.append(f'| {row["hops_or_direct_links"]} | {row["scenario"]} | {row["codec"]} | {row["compression"]} | {amount} | {savings} |')
    (directory / 'report.md').write_text('\n'.join(lines) + '\n')


def main():
    bench.handle_termination()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--checkout')
    parser.add_argument('--network', choices=('fips', 'direct'), default='fips')
    parser.add_argument('--image', required=True)
    parser.add_argument('--binary', default=str(bench.ROOT / 'target/release/examples/transport_bench'))
    parser.add_argument('--campaign', required=True)
    parser.add_argument('--hops', type=int, nargs='+', choices=range(5), default=None)
    parser.add_argument('--codec', choices=bench.CODECS, nargs='+', default=list(bench.CODECS))
    parser.add_argument('--mode', choices=bench.MODES, nargs='+', default=list(bench.MODES))
    parser.add_argument('--scenario', nargs='+', default=['mixed', 'sync:90:hex', 'sync:90:raw'])
    parser.add_argument('--count', type=int, default=16)
    parser.add_argument('--repetitions', type=int, default=1)
    parser.add_argument('--timeout', type=int, default=120)
    parser.add_argument('--idle-seconds', type=float, default=5)
    parser.add_argument('--delay-ms', type=float, default=0)
    parser.add_argument('--jitter-ms', type=float, default=0)
    parser.add_argument('--loss', type=float, default=0)
    parser.add_argument('--rate-mbit', type=float, default=0)
    parser.add_argument('--dry-run', action='store_true')
    args = parser.parse_args()
    if min(args.delay_ms, args.jitter_ms, args.loss, args.rate_mbit, args.idle_seconds) < 0 or args.loss > 100 or (args.jitter_ms and not args.delay_ms):
        parser.error('invalid impairment/idle parameters')
    impaired = any((args.delay_ms, args.jitter_ms, args.loss, args.rate_mbit))
    if args.network == 'fips' and not args.checkout:
        parser.error('FIPS requires pinned external checkout')
    if args.hops is None:
        args.hops = [1] if args.network == 'direct' else list(range(1 if impaired else 0, 5))
    if (args.network == 'direct' and args.hops != [1]) or (impaired and 0 in args.hops):
        parser.error('direct uses one link; zero-hop FIPS reference runs once unshaped')
    if args.count < 1 or args.repetitions < 1 or args.timeout < 1 or any(s.startswith(('live:', 'reconnect')) for s in args.scenario):
        parser.error('positive counts required; network suite accepts finite single-connection workloads')
    seed = tomllib.loads(bench.CONFIG.read_text())['seed']
    schedule = []
    for rep in range(args.repetitions):
        block = [(hop, codec, mode, rep, scenario) for hop in args.hops for scenario in args.scenario for codec in args.codec for mode in args.mode if not (scenario.endswith(':raw') and codec == 'json')]
        random.Random(seed ^ rep).shuffle(block)
        schedule.extend(block)
    if args.dry_run:
        print(json.dumps({'cells': len(schedule), 'minimum_idle_seconds': len(schedule) * args.idle_seconds, 'parameters': vars(args)}, indent=2))
        return
    chain = Direct(args) if args.network == 'direct' else Chain(args)
    try:
        chain.prepare()
        bench.save(chain.directory / 'schedule.json', schedule)
        rows = [chain.cell(*cell) for cell in schedule]
        chain.stop_sampler()
        for name, expected in chain.input_hashes.items():
            path = args.binary if name == 'endpoint' else bench.CONFIG if name == 'config' else bench.ROOT / 'scripts' / name
            if bench.digest(path) != expected:
                raise ValueError('network driver/build input changed during run')
        network_report(chain.directory)
        if any(r['outcome'] != 'success' for r in rows):
            raise ValueError('network campaign has failed cells')
    except (OSError, ValueError, subprocess.SubprocessError, KeyboardInterrupt) as error:
        bench.save(chain.directory / 'unavailable.json', {'evidence': 'unavailable', 'reason': str(error) or 'interrupted'})
        raise
    finally:
        chain.cleanup()


if __name__ == '__main__':
    main()
