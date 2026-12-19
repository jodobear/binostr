//! Public seeded test keys. Nostr library owns encryption and decryption.
use super::{dataset, socket::Result};
use binostr::NostrEvent;
use nostr::{
    nips::{nip04, nip44},
    Event, EventBuilder, JsonUtil, Keys, Kind, SecretKey, Tag, Timestamp, UnsignedEvent,
};
use rand::{RngCore, SeedableRng};

fn keys(index: u64) -> Result<Keys> {
    let bytes = dataset::secret_bytes(dataset::SEED, index);
    Ok(Keys::new(SecretKey::from_slice(&bytes)?))
}
pub fn generate(count: usize, gift_wrap: bool) -> Result<Vec<NostrEvent>> {
    let recipient = keys(u64::MAX - 1)?;
    let mut rng = rand::rngs::StdRng::seed_from_u64(dataset::SEED);
    let secp = nostr::secp256k1::Secp256k1::new();
    let mut events = Vec::with_capacity(count);
    for index in 0..count {
        let sender_index = index as u64 % 64;
        let sender = keys(sender_index)?;
        let length = [32, 140, 1000, 4096, 16384][index % 5];
        let mut text = vec![0; length];
        rng.fill_bytes(&mut text);
        let plaintext: String = text
            .into_iter()
            .map(|v| char::from(b'a' + v % 26))
            .collect();
        let tag = vec!["p".into(), recipient.public_key().to_hex()];
        let (kind, content, signing_index) = if gift_wrap {
            let mut rumor = EventBuilder::new(Kind::PrivateDirectMessage, &plaintext)
                .tags([Tag::public_key(recipient.public_key())])
                .custom_created_at(Timestamp::from(dataset::EPOCH as u64))
                .build(sender.public_key());
            rumor.ensure_id();
            let seal_content = nip44::encrypt_with_rng(
                &mut rng,
                sender.secret_key(),
                &recipient.public_key(),
                rumor.as_json(),
                nip44::Version::V2,
            )?;
            let seal = EventBuilder::new(Kind::Seal, seal_content)
                .custom_created_at(Timestamp::from(dataset::EPOCH as u64 - 86400))
                .build(sender.public_key())
                .sign_with_ctx(&secp, &mut rng, &sender)?;
            let signing_index = index as u64 ^ (1 << 63);
            let anonymous = keys(signing_index)?;
            let content = nip44::encrypt_with_rng(
                &mut rng,
                anonymous.secret_key(),
                &recipient.public_key(),
                seal.as_json(),
                nip44::Version::V2,
            )?;
            let decoded =
                nip44::decrypt(recipient.secret_key(), &anonymous.public_key(), &content)?;
            let decoded_seal = Event::from_json(decoded)?;
            decoded_seal.verify()?;
            let decoded_rumor = UnsignedEvent::from_json(nip44::decrypt(
                recipient.secret_key(),
                &decoded_seal.pubkey,
                &decoded_seal.content,
            )?)?;
            if decoded_rumor != rumor || decoded_seal.pubkey != sender.public_key() {
                return Err("gift-wrap fixture did not decrypt to original rumor".into());
            }
            (1059, content, signing_index)
        } else {
            let content = nip04::encrypt_with_rng(
                &mut rng,
                sender.secret_key(),
                &recipient.public_key(),
                &plaintext,
            )?;
            if nip04::decrypt(recipient.secret_key(), &sender.public_key(), &content)? != plaintext
            {
                return Err("NIP-04 fixture did not decrypt".into());
            }
            (4, content, sender_index)
        };
        let event = dataset::signed(
            dataset::SEED,
            signing_index,
            kind,
            content,
            vec![tag],
            dataset::EPOCH + index as i64,
        );
        binostr::validation::validate(&event, &Default::default())?;
        events.push(event);
    }
    Ok(events)
}
