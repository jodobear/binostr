//! Benchmark protocol adapters. Events retain existing JSON/positional profiles.

use crate::{
    event::NostrEventJson,
    positional::{EventOwned, EventRef},
    stats::Format,
    NostrEvent,
};
use serde::{
    de::{self, SeqAccess, Visitor},
    ser::{SerializeMap, SerializeSeq},
    Deserialize, Deserializer, Serialize, Serializer,
};
use std::{collections::BTreeMap, fmt, io::Cursor};

pub const MAX_MESSAGE_BYTES: usize = 2 << 20;
pub const NEG_FRAME_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum NegPayload {
    Hex(String),
    Raw(serde_bytes::ByteBuf),
}
impl<'de> Deserialize<'de> for NegPayload {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Payload;
        impl<'de> Visitor<'de> for Payload {
            type Value = NegPayload;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("hex text or raw Negentropy bytes")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if value.len() > NEG_FRAME_BYTES * 2 {
                    return Err(E::custom("Negentropy frame limit"));
                }
                Ok(NegPayload::Hex(value.into()))
            }
            fn visit_bytes<E: de::Error>(self, value: &[u8]) -> Result<Self::Value, E> {
                if value.len() > NEG_FRAME_BYTES {
                    return Err(E::custom("Negentropy frame limit"));
                }
                Ok(NegPayload::Raw(value.to_vec().into()))
            }
        }
        deserializer.deserialize_any(Payload)
    }
}
impl NegPayload {
    pub fn new(bytes: Vec<u8>, raw: bool) -> Self {
        if raw {
            Self::Raw(bytes.into())
        } else {
            Self::Hex(hex::encode(bytes))
        }
    }
    pub fn bytes(&self) -> Result<Vec<u8>, ProtocolError> {
        let bytes = match self {
            Self::Hex(text) => {
                hex::decode(text).map_err(|e| ProtocolError::Malformed(e.to_string()))?
            }
            Self::Raw(bytes) => bytes.to_vec(),
        };
        if bytes.len() > NEG_FRAME_BYTES {
            return Err(ProtocolError::Malformed("Negentropy frame limit".into()));
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CountResponse {
    pub count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approximate: Option<bool>,
}
impl Serialize for CountResponse {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map =
            serializer.serialize_map(Some(1 + usize::from(self.approximate.is_some())))?;
        map.serialize_entry("count", &self.count)?;
        if let Some(value) = self.approximate {
            map.serialize_entry("approximate", &value)?;
        }
        map.end()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authors: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<u16>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(flatten)]
    pub tags: BTreeMap<String, Vec<String>>,
}
impl Filter {
    pub fn matches(&self, event: &NostrEvent) -> bool {
        self.ids
            .as_ref()
            .is_none_or(|v| v.contains(&event.id_hex()))
            && self
                .authors
                .as_ref()
                .is_none_or(|v| v.contains(&event.pubkey_hex()))
            && self.kinds.as_ref().is_none_or(|v| v.contains(&event.kind))
            && self.since.is_none_or(|v| event.created_at >= v)
            && self.until.is_none_or(|v| event.created_at <= v)
            && self.tags.iter().all(|(key, values)| {
                key.strip_prefix('#').is_some_and(|name| {
                    event.tags.iter().any(|tag| {
                        tag.first().is_some_and(|key| key == name)
                            && tag.get(1).is_some_and(|value| values.contains(value))
                    })
                })
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Publish(NostrEvent),
    Event(String, NostrEvent),
    Req(String, Vec<Filter>),
    Ok(String, bool, String),
    Eose(String),
    Close(String),
    AuthChallenge(String),
    Auth(NostrEvent),
    Count(String, Vec<Filter>),
    CountResult(String, CountResponse),
    Closed(String, String),
    Notice(String),
    NegOpen(String, Filter, NegPayload),
    NegMsg(String, NegPayload),
    NegClose(String),
    NegErr(String, String),
}

struct EventWire<'a>(&'a NostrEvent);
impl Serialize for EventWire<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            NostrEventJson::from(self.0).serialize(serializer)
        } else {
            EventRef::from(self.0).serialize(serializer)
        }
    }
}
struct EventDecoded(NostrEvent);
impl<'de> Deserialize<'de> for EventDecoded {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let event = if deserializer.is_human_readable() {
            NostrEventJson::deserialize(deserializer)?
                .try_into()
                .map_err(de::Error::custom)?
        } else {
            EventOwned::deserialize(deserializer)?
                .try_into()
                .map_err(de::Error::custom)?
        };
        Ok(Self(event))
    }
}
impl Serialize for Message {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let len = match self {
            Self::Publish(_)
            | Self::Eose(_)
            | Self::Close(_)
            | Self::AuthChallenge(_)
            | Self::Auth(_)
            | Self::Notice(_)
            | Self::NegClose(_) => 2,
            Self::Event(..)
            | Self::CountResult(..)
            | Self::Closed(..)
            | Self::NegMsg(..)
            | Self::NegErr(..) => 3,
            Self::Ok(..) | Self::NegOpen(..) => 4,
            Self::Req(_, filters) | Self::Count(_, filters) => filters.len() + 2,
        };
        let mut seq = serializer.serialize_seq(Some(len))?;
        match self {
            Self::Publish(event) => {
                seq.serialize_element("EVENT")?;
                seq.serialize_element(&EventWire(event))?;
            }
            Self::Event(id, event) => {
                seq.serialize_element("EVENT")?;
                seq.serialize_element(id)?;
                seq.serialize_element(&EventWire(event))?;
            }
            Self::Req(id, filters) | Self::Count(id, filters) => {
                seq.serialize_element(if matches!(self, Self::Req(..)) {
                    "REQ"
                } else {
                    "COUNT"
                })?;
                seq.serialize_element(id)?;
                for filter in filters {
                    seq.serialize_element(filter)?;
                }
            }
            Self::Ok(id, accepted, reason) => {
                seq.serialize_element("OK")?;
                seq.serialize_element(id)?;
                seq.serialize_element(accepted)?;
                seq.serialize_element(reason)?;
            }
            Self::Eose(id) => {
                seq.serialize_element("EOSE")?;
                seq.serialize_element(id)?;
            }
            Self::Close(id) => {
                seq.serialize_element("CLOSE")?;
                seq.serialize_element(id)?;
            }
            Self::AuthChallenge(challenge) => {
                seq.serialize_element("AUTH")?;
                seq.serialize_element(challenge)?;
            }
            Self::Auth(event) => {
                seq.serialize_element("AUTH")?;
                seq.serialize_element(&EventWire(event))?;
            }
            Self::CountResult(id, result) => {
                seq.serialize_element("COUNT")?;
                seq.serialize_element(id)?;
                seq.serialize_element(result)?;
            }
            Self::Closed(id, reason) | Self::NegErr(id, reason) => {
                seq.serialize_element(if matches!(self, Self::Closed(..)) {
                    "CLOSED"
                } else {
                    "NEG-ERR"
                })?;
                seq.serialize_element(id)?;
                seq.serialize_element(reason)?;
            }
            Self::Notice(reason) => {
                seq.serialize_element("NOTICE")?;
                seq.serialize_element(reason)?;
            }
            Self::NegOpen(id, filter, payload) => {
                seq.serialize_element("NEG-OPEN")?;
                seq.serialize_element(id)?;
                seq.serialize_element(filter)?;
                seq.serialize_element(payload)?;
            }
            Self::NegMsg(id, payload) => {
                seq.serialize_element("NEG-MSG")?;
                seq.serialize_element(id)?;
                seq.serialize_element(payload)?;
            }
            Self::NegClose(id) => {
                seq.serialize_element("NEG-CLOSE")?;
                seq.serialize_element(id)?;
            }
        }
        seq.end()
    }
}
fn required<'de, T: Deserialize<'de>, A: SeqAccess<'de>>(seq: &mut A) -> Result<T, A::Error> {
    seq.next_element()?
        .ok_or_else(|| de::Error::custom("missing message field"))
}
impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MessageVisitor(bool);
        impl<'de> Visitor<'de> for MessageVisitor {
            type Value = Message;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("Nostr message array")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Message, A::Error> {
                let verb: String = required(&mut seq)?;
                let message = match verb.as_str() {
                    "EVENT" => {
                        // EVENT's second field is event object/array for publish, text for delivery.
                        #[derive(Deserialize)]
                        #[serde(untagged)]
                        enum First {
                            Id(String),
                            Json(NostrEventJson),
                            Packed(EventOwned),
                        }
                        match required::<First, _>(&mut seq)? {
                            First::Id(id) => {
                                Message::Event(id, required::<EventDecoded, _>(&mut seq)?.0)
                            }
                            First::Json(event) if self.0 => {
                                Message::Publish(event.try_into().map_err(de::Error::custom)?)
                            }
                            First::Packed(event) if !self.0 => {
                                Message::Publish(event.try_into().map_err(de::Error::custom)?)
                            }
                            _ => return Err(de::Error::custom("event profile mismatch")),
                        }
                    }
                    "REQ" => {
                        let id = required(&mut seq)?;
                        let mut filters = Vec::new();
                        while let Some(filter) = seq.next_element()? {
                            if filters.len() == 64 {
                                return Err(de::Error::custom("too many filters"));
                            }
                            filters.push(filter);
                        }
                        if filters.is_empty() {
                            return Err(de::Error::custom("REQ needs filter"));
                        }
                        return Ok(Message::Req(id, filters));
                    }
                    "OK" => Message::Ok(
                        required(&mut seq)?,
                        required(&mut seq)?,
                        required(&mut seq)?,
                    ),
                    "EOSE" => Message::Eose(required(&mut seq)?),
                    "CLOSE" => Message::Close(required(&mut seq)?),
                    "AUTH" => {
                        #[derive(Deserialize)]
                        #[serde(untagged)]
                        enum AuthField {
                            Challenge(String),
                            Json(NostrEventJson),
                            Packed(EventOwned),
                        }
                        match required(&mut seq)? {
                            AuthField::Challenge(value) => Message::AuthChallenge(value),
                            AuthField::Json(event) if self.0 => {
                                Message::Auth(event.try_into().map_err(de::Error::custom)?)
                            }
                            AuthField::Packed(event) if !self.0 => {
                                Message::Auth(event.try_into().map_err(de::Error::custom)?)
                            }
                            _ => return Err(de::Error::custom("AUTH profile mismatch")),
                        }
                    }
                    "COUNT" => {
                        let id = required(&mut seq)?;
                        #[derive(Deserialize)]
                        #[serde(untagged)]
                        enum Field {
                            Result(CountResponse),
                            Filter(Filter),
                        }
                        match required(&mut seq)? {
                            Field::Result(result) => Message::CountResult(id, result),
                            Field::Filter(filter) => {
                                let mut filters = vec![filter];
                                while let Some(filter) = seq.next_element()? {
                                    if filters.len() == 64 {
                                        return Err(de::Error::custom("too many filters"));
                                    }
                                    filters.push(filter);
                                }
                                return Ok(Message::Count(id, filters));
                            }
                        }
                    }
                    "CLOSED" => Message::Closed(required(&mut seq)?, required(&mut seq)?),
                    "NOTICE" => Message::Notice(required(&mut seq)?),
                    "NEG-OPEN" => Message::NegOpen(
                        required(&mut seq)?,
                        required(&mut seq)?,
                        required(&mut seq)?,
                    ),
                    "NEG-MSG" => Message::NegMsg(required(&mut seq)?, required(&mut seq)?),
                    "NEG-CLOSE" => Message::NegClose(required(&mut seq)?),
                    "NEG-ERR" => Message::NegErr(required(&mut seq)?, required(&mut seq)?),
                    _ => return Err(de::Error::custom("unsupported message")),
                };
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("extra message field"));
                }
                Ok(message)
            }
        }
        let human = deserializer.is_human_readable();
        deserializer.deserialize_seq(MessageVisitor(human))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    #[error("unsupported transport codec")]
    UnsupportedCodec,
    #[error("message exceeds 2 MiB")]
    TooLarge,
    #[error("malformed message: {0}")]
    Malformed(String),
    #[error("trailing wire data")]
    TrailingData,
}
pub fn encode(message: &Message, format: Format) -> Result<Vec<u8>, ProtocolError> {
    check(message, format)?;
    let mut bytes = Vec::new();
    match format {
        Format::Json => {
            bytes =
                serde_json::to_vec(message).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
        Format::CborPacked => ciborium::into_writer(message, &mut bytes)
            .map_err(|e| ProtocolError::Malformed(e.to_string()))?,
        Format::MessagePack => {
            bytes =
                rmp_serde::to_vec(message).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
        _ => return Err(ProtocolError::UnsupportedCodec),
    }
    if bytes.len() >= MAX_MESSAGE_BYTES {
        return Err(ProtocolError::TooLarge);
    }
    Ok(bytes)
}
pub fn decode(bytes: &[u8], format: Format) -> Result<Message, ProtocolError> {
    if bytes.len() >= MAX_MESSAGE_BYTES {
        return Err(ProtocolError::TooLarge);
    }
    let mut cursor = Cursor::new(bytes);
    let message = match format {
        Format::Json => {
            serde_json::from_slice(bytes).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
        Format::CborPacked => ciborium::from_reader(&mut cursor)
            .map_err(|e| ProtocolError::Malformed(e.to_string()))?,
        Format::MessagePack => Message::deserialize(&mut rmp_serde::Deserializer::new(&mut cursor))
            .map_err(|e| ProtocolError::Malformed(e.to_string()))?,
        _ => return Err(ProtocolError::UnsupportedCodec),
    };
    if format != Format::Json && cursor.position() != bytes.len() as u64 {
        return Err(ProtocolError::TrailingData);
    }
    check(&message, format)?;
    Ok(message)
}

fn check(message: &Message, format: Format) -> Result<(), ProtocolError> {
    let malformed = |reason: &str| ProtocolError::Malformed(reason.into());
    let filters = match message {
        Message::Req(_, filters) | Message::Count(_, filters) => filters.as_slice(),
        Message::NegOpen(_, filter, _) => std::slice::from_ref(filter),
        _ => &[],
    };
    if matches!(message, Message::Req(..) | Message::Count(..))
        && (filters.is_empty() || filters.len() > 64)
    {
        return Err(malformed("filter count limit"));
    }
    for filter in filters {
        if filter.ids.as_ref().is_some_and(|v| v.len() > 1024)
            || filter.authors.as_ref().is_some_and(|v| v.len() > 1024)
            || filter.kinds.as_ref().is_some_and(|v| v.len() > 1024)
            || filter.tags.len() > 64
            || filter
                .tags
                .iter()
                .any(|(key, values)| !key.starts_with('#') || key.len() > 64 || values.len() > 1024)
        {
            return Err(malformed("filter collection limit"));
        }
    }
    if let Message::NegOpen(_, _, payload) | Message::NegMsg(_, payload) = message {
        if format == Format::Json && matches!(payload, NegPayload::Raw(_)) {
            return Err(malformed("JSON raw Negentropy unsupported"));
        }
        payload.bytes()?;
    }
    Ok(())
}
