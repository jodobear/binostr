#!/usr/bin/env python3
"""Export compact reports plus hashes of retained transport evidence."""
import argparse
import collections
import hashlib
import json
import shutil
import statistics
import tarfile
from pathlib import Path

import transport_bench as bench
import transport_network as network


def file_digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def save_compact(path, value):
    path.write_text(json.dumps(value, separators=(',', ':')) + '\n')


def stock_report(source, rows):
    groups = collections.defaultdict(list)
    for row in rows:
        groups[row['scenario'], row['compression']].append(row)
    result = []
    lines = ['# Stock strfry JSON reference', '', 'Separate native persistence/cache implementation. Bidirectional takeover unsupported.', '',
             '| Case | PMD | Success / runs | TCP bytes median [min, max] |', '|---|---|---:|---:|']
    for (scenario, mode), runs in sorted(groups.items()):
        good = [r for r in runs if r['outcome'] == 'success']
        values = [r['client']['traffic']['tx']['bytes'] + r['client']['traffic']['rx']['bytes'] for r in good]
        amount = f'{statistics.median(values):g} [{min(values)}, {max(values)}]' if values else 'unavailable'
        result.append({'scenario': scenario, 'compression': mode, 'runs': len(runs), 'success': len(good),
                       'outcomes': dict(collections.Counter(r['outcome'] for r in runs)), 'tcp_stream_bytes_points': values})
        lines.append(f'| {scenario} | {mode} | {len(good)} / {len(runs)} | {amount} |')
    bench.save(source / 'report.json', {'peer': 'stock_strfry', 'rows': result})
    (source / 'report.md').write_text('\n'.join(lines) + '\n')

def chart(report, destination):
    keys = ('scenario', 'codec', 'compression', 'tcp_stream_bytes', 'cpu_ns_points', 'per_run', 'sync_ns_points')
    rows = [{key: row[key] for key in keys if key in row} for row in json.loads(report.read_text())['rows']]
    data = json.dumps(rows).replace('<', '\\u003c')
    html = r'''<!doctype html>
<html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<style>
:root{font-family:var(--font-sans,sans-serif);color:var(--foreground,inherit)}
html,body{margin:0}select{font:inherit;margin:4px 12px 8px 0;max-width:100%;color:inherit;background:var(--card,transparent);border:1px solid var(--border,currentColor);border-radius:var(--radius,4px)}
.plot{overflow-x:auto}svg{height:320px;width:100%;min-width:580px}text{fill:var(--foreground,currentColor);font:12px var(--font-sans,sans-serif)}
p{font-size:13px;color:var(--muted-foreground,inherit)}
</style></head><body>
<label>Case <select id="scenario"></select></label><label>Metric <select id="metric"><option value="tcp">TCP bytes</option><option value="cpu">Endpoint CPU, ms</option><option value="p95">Per-run p95, ms</option><option value="sync">Sync time, ms</option></select></label>
<div class="plot"><svg id="plot" viewBox="0 0 720 320" role="img" aria-label="Measured codec and compression comparison"></svg></div>
<p>Points: independent repetitions. Bars: median; whiskers: range. CPU sums client + relay. Per-run p95, never pooled. Descriptive results; missing values stay unavailable.</p>
<script>
const rows=__DATA__, scenario=document.getElementById('scenario'), metric=document.getElementById('metric'), svg=document.getElementById('plot');
for(const name of [...new Set(rows.map(r=>r.scenario))]) scenario.add(new Option(name,name));
if([...scenario.options].some(o=>o.value==='mixed')) scenario.value='mixed';
function points(r){const k=metric.value;
 return (k==='tcp' ? r.tcp_stream_bytes?.points : k==='cpu' ? r.cpu_ns_points?.map(v=>v/1e6) : k==='sync' ? r.sync_ns_points?.map(v=>v/1e6) : r.per_run?.map(v=>v.p95_ns===null ? null : v.p95_ns/1e6))?.filter(Number.isFinite).sort((a,b)=>a-b)||[];}
function node(tag,attrs,text){const e=document.createElementNS('http://www.w3.org/2000/svg',tag);for(const [k,v] of Object.entries(attrs))e.setAttribute(k,v);if(text!==undefined)e.textContent=text;svg.append(e);return e;}
function draw(){svg.replaceChildren();const cells=rows.filter(r=>r.scenario===scenario.value), series=cells.map(r=>({r,p:points(r)})), max=Math.max(1,...series.flatMap(s=>s.p)), y=v=>265-v/max*235;
 for(let i=0;i<=4;i++){const v=max*i/4;node('line',{x1:66,x2:710,y1:y(v),y2:y(v),stroke:'var(--border,currentColor)',opacity:.25});node('text',{x:60,y:y(v)+4,'text-anchor':'end'},v.toLocaleString(undefined,{maximumFractionDigits:1}));}
 const w=640/Math.max(1,series.length);
 series.forEach(({r,p},i)=>{const x=70+w*(i+.5), color='var(--chart-'+(1+['json','cbor_packed','msgpack'].indexOf(r.codec))+',currentColor)';
 node('text',{x,y:285,'text-anchor':'middle'},r.codec==='cbor_packed'?'CBOR':r.codec==='msgpack'?'MsgPack':'JSON');node('text',{x,y:302,'text-anchor':'middle'},r.compression);
 if(!p.length){node('text',{x,y:245,'text-anchor':'middle'},'n/a');return;}
 const median=p.length%2?p[(p.length-1)/2]:(p[p.length/2-1]+p[p.length/2])/2;
 const bar=node('rect',{x:x-w*.3,y:y(median),width:w*.6,height:265-y(median),fill:color,opacity:r.compression==='off'?1:r.compression==='takeover'?.65:.35});
 const title=document.createElementNS('http://www.w3.org/2000/svg','title');title.textContent='Median '+median.toFixed(2)+'; range '+p[0].toFixed(2)+'–'+p.at(-1).toFixed(2)+'; n='+p.length;bar.append(title);
 node('line',{x1:x,x2:x,y1:y(p[0]),y2:y(p.at(-1)),stroke:'var(--foreground,currentColor)'});
 for(const v of p)node('circle',{cx:x,cy:y(v),r:2.5,fill:'var(--foreground,currentColor)'});
 });}
scenario.onchange=metric.onchange=draw;draw();
</script></body></html>
'''
    destination.write_text(html.replace('__DATA__', data))


def export(source, destination, archive=None):
    source, destination = source.resolve(), destination.resolve()
    if source == destination or source in destination.parents or destination in source.parents:
        raise ValueError('source and export directories must be separate')
    rows = [json.loads(p.read_text()) for p in sorted(source.glob('*/result.json'))]
    if not rows:
        raise ValueError('no measured cells to export')
    if (source / 'campaign.json').exists():
        bench.report(source)
    elif (source / 'network.json').exists():
        network.network_report(source)
    elif (source / 'baseline.json').exists():
        stock_report(source, rows)
    else:
        raise ValueError('unknown campaign type')
    destination.mkdir(parents=True, exist_ok=False)
    for name in ('campaign.json', 'network.json', 'baseline.json', 'summary.json', 'report.json', 'report.md', 'schedule.json', 'host-conditions.json', 'cleanup.json'):
        path = source / name
        if path.exists():
            if path.suffix == '.json':
                save_compact(destination / name, json.loads(path.read_text()))
            else:
                shutil.copyfile(path, destination / name)
    files = []
    for path in sorted(source.rglob('*')):
        if path.is_file():
            files.append({'path': str(path.relative_to(source)), 'bytes': path.stat().st_size, 'sha256': file_digest(path)})
    manifest = {'schema_version': 1, 'retained_source': str(source), 'evidence': 'measured',
                'metric_policy': 'legacy peak RSS without rss_source may include launcher memory; processed endpoint reports mark it unavailable; raw counters retained',
                'outcomes': dict(collections.Counter(r['outcome'] for r in rows)), 'files': files,
                'failed_or_unsupported': [{'scenario': r['scenario'], 'codec': r['codec'], 'compression': r['compression'], 'outcome': r['outcome'], 'error': r.get('error')} for r in rows if r['outcome'] != 'success'],
                'exporter_sha256': file_digest(Path(__file__).resolve()),
                'note': 'raw latency, process logs and captures retained at source; reports descriptive; no production claim'}
    if archive:
        archive = archive.resolve()
        if source in archive.parents or archive.exists():
            raise ValueError('archive must be a new path outside source')
        archive.parent.mkdir(parents=True, exist_ok=True)
        with tarfile.open(archive, 'w:gz') as target:
            target.add(source, arcname=source.name)
        manifest['archive'] = {'path': str(archive), 'bytes': archive.stat().st_size, 'sha256': file_digest(archive)}
    if (source / 'campaign.json').exists() and json.loads((source / 'campaign.json').read_text())['variant'] == 'timing':
        chart(source / 'report.json', destination / 'comparison.html')
    save_compact(destination / 'evidence.json', manifest)
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--archive', type=Path)
    args = parser.parse_args()
    export(args.source, args.output, args.archive)


if __name__ == '__main__':
    main()
