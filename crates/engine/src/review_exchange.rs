//! Bounded, local review exchange wire format. This module is intentionally disconnected
//! from Session, the file system and the UI: decoding never authorizes navigation, import,
//! a local Review decision, or a source change. See docs/REVIEW-EXCHANGE.en.md.

use std::{
    collections::{HashMap, HashSet},
    fmt, io,
    marker::PhantomData,
};

use serde::{Deserialize, Serialize, de};
use sha2::{Digest, Sha256};

pub const FORMAT: &str = "pho-typeset-review-exchange";
pub const VERSION: u32 = 2;
pub const MAX_PACKET_BYTES: usize = 512 * 1024;
pub const MAX_THREADS: usize = 500;
pub const MAX_SOURCE_VERSIONS: usize = 500;
pub const MAX_REPLIES_PER_THREAD: usize = 128;
pub const MAX_REPLIES: usize = 2_000;
pub const MAX_REPLY_DEPTH: usize = 8;
pub const MAX_PATH_BYTES: usize = 4 * 1024;
pub const MAX_PATH_COMPONENTS: usize = 64;
pub const MAX_TEXT_CHARS: usize = 12_000;
pub const MAX_SOURCE_BYTES: u64 = pho_typeset_project::MAX_FILE_BYTES;

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("review exchange exceeds the {MAX_PACKET_BYTES}-byte limit")]
    TooLarge,
    #[error("invalid review exchange JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid review exchange: {0}")]
    Invalid(&'static str),
    #[error("could not generate a review identifier: {0}")]
    Entropy(String),
}

pub type CodecResult<T> = Result<T, CodecError>;

fn require(condition: bool, message: &'static str) -> CodecResult<()> {
    if condition { Ok(()) } else { Err(CodecError::Invalid(message)) }
}

// Option<T> ordinarily accepts an absent member as well as JSON null. Every nullable v2
// member is required by the format; use this deserializer without a serde default.
pub(crate) fn required_optional<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: de::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

// A serde-derived struct can also accept a positional sequence. The wire schema
// requires JSON objects, including every nested record. Preserve duplicate members
// by passing the map access directly to the concrete struct visitor, never a Value.
pub(crate) fn read_object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: de::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Visitor<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Visitor<T> {
        type Value = T;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a review exchange object")
        }
        fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(de::value::MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(Visitor::<T>(PhantomData))
}

pub(crate) struct Object<T>(pub(crate) T);
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_object(deserializer).map(Self)
    }
}

// Never use an untrusted sequence length as an allocation size. Stop at the cap rather
// than deserialize/retain an unlimited vector before validating. The overall byte limit
// also bounds JSON parsing and the aggregate reply count is checked across all threads.
pub(crate) fn bounded_list<'de, D, T, const LIMIT: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: de::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Visitor<T, const LIMIT: usize>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const LIMIT: usize> de::Visitor<'de> for Visitor<T, LIMIT> {
        type Value = Vec<T>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "an array of at most {LIMIT} review records")
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut sequence: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while items.len() < LIMIT {
                let Some(item) = sequence.next_element()? else { return Ok(items) };
                items.push(item);
            }
            if sequence.next_element::<de::IgnoredAny>()?.is_some() {
                return Err(de::Error::custom("review exchange array exceeds its record limit"));
            }
            Ok(items)
        }
    }
    deserializer.deserialize_seq(Visitor::<T, LIMIT>(PhantomData))
}

pub(crate) fn bounded_objects<'de, D, T, const LIMIT: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: de::Deserializer<'de>,
    T: Deserialize<'de>,
{
    bounded_list::<D, Object<T>, LIMIT>(deserializer).map(|records| records.into_iter().map(|Object(record)| record).collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    Resolved,
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Only the literal string is a valid status, not an externally tagged enum object.
        match String::deserialize(deserializer)?.as_str() {
            "open" => Ok(Self::Open),
            "resolved" => Ok(Self::Resolved),
            value => Err(de::Error::unknown_variant(value, &["open", "resolved"])),
        }
    }
}

impl Status {
    fn wire(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceVersion {
    pub path: String,
    pub byte_len: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub path: String,
    #[serde(deserialize_with = "required_optional")]
    pub source_sha256: Option<String>,
    pub start_char: u64,
    pub end_char: u64,
    pub quote: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    pub reply_id: String,
    #[serde(deserialize_with = "required_optional")]
    pub parent_reply_id: Option<String>,
    pub revision: String,
    #[serde(deserialize_with = "required_optional")]
    pub base_revision: Option<String>,
    pub order_hint: u64,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thread {
    pub thread_id: String,
    pub revision: String,
    #[serde(deserialize_with = "required_optional")]
    pub base_revision: Option<String>,
    #[serde(deserialize_with = "read_object")]
    pub anchor: Anchor,
    pub body: String,
    #[serde(deserialize_with = "required_optional")]
    pub proposal: Option<String>,
    pub status: Status,
    #[serde(deserialize_with = "read_replies")]
    pub replies: Vec<Reply>,
}

fn read_replies<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec<Reply>, D::Error> {
    bounded_objects::<D, Reply, MAX_REPLIES_PER_THREAD>(deserializer)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangePacket {
    pub format: String,
    pub version: u32,
    pub series_id: String,
    pub exchange_id: String,
    #[serde(deserialize_with = "required_optional")]
    pub previous_exchange_id: Option<String>,
    pub manifest_sha256: String,
    pub payload_sha256: String,
    #[serde(deserialize_with = "read_sources")]
    pub source_versions: Vec<SourceVersion>,
    #[serde(deserialize_with = "read_threads")]
    pub threads: Vec<Thread>,
}

fn read_sources<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec<SourceVersion>, D::Error> {
    bounded_objects::<D, SourceVersion, MAX_SOURCE_VERSIONS>(deserializer)
}

fn read_threads<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec<Thread>, D::Error> {
    bounded_objects::<D, Thread, MAX_THREADS>(deserializer)
}

/// Portable legacy fields only. No local Pending/Accepted/Rejected marker, source version,
/// or undo receipt exists in a decoded legacy record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LegacyComment {
    pub file: String,
    pub start: u64,
    pub end: u64,
    pub quote: String,
    pub text: String,
    pub resolved: bool,
    pub replies: Vec<LegacyReply>,
    pub suggestion: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LegacyReply {
    pub text: String,
    pub parent: Option<u64>,
}

enum LegacyDecision {
    Pending,
    Accepted,
    Rejected,
}

impl<'de> Deserialize<'de> for LegacyDecision {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match String::deserialize(deserializer)?.as_str() {
            "pending" => Ok(Self::Pending),
            "accepted" => Ok(Self::Accepted),
            "rejected" => Ok(Self::Rejected),
            value => Err(de::Error::unknown_variant(value, &["pending", "accepted", "rejected"])),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LegacyReplyFields {
    text: String,
    #[serde(default)]
    parent: Option<u64>,
}

pub(crate) enum LegacyWireReply {
    Plain(String),
    Threaded(LegacyReplyFields),
}

impl<'de> Deserialize<'de> for LegacyWireReply {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The only accepted legacy forms are a string and a strict object. Avoid an
        // untagged generic value buffer (including accidental positional struct arrays).
        struct Visitor;
        impl<'de> de::Visitor<'de> for Visitor {
            type Value = LegacyWireReply;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a legacy reply string or object")
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Self::Value, E> {
                Ok(LegacyWireReply::Plain(text.to_owned()))
            }
            fn visit_string<E: de::Error>(self, text: String) -> Result<Self::Value, E> {
                Ok(LegacyWireReply::Plain(text))
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                LegacyReplyFields::deserialize(de::value::MapAccessDeserializer::new(map)).map(LegacyWireReply::Threaded)
            }
        }
        deserializer.deserialize_any(Visitor)
    }
}

impl From<LegacyWireReply> for LegacyReply {
    fn from(reply: LegacyWireReply) -> Self {
        match reply {
            LegacyWireReply::Plain(text) => Self { text, parent: None },
            LegacyWireReply::Threaded(fields) => Self { text: fields.text, parent: fields.parent },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyWireComment {
    file: String,
    start: u64,
    end: u64,
    quote: String,
    text: String,
    resolved: bool,
    #[serde(default, deserialize_with = "read_legacy_replies")]
    replies: Vec<LegacyWireReply>,
    #[serde(default)]
    suggestion: Option<String>,
    // A packet must never dictate a local decision. Validate the known legacy field's
    // syntax, then strip it; shared status comes solely from the resolved flag.
    #[serde(default, rename = "decision")]
    _decision: Option<LegacyDecision>,
}

pub(crate) fn read_legacy_replies<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec<LegacyWireReply>, D::Error> {
    bounded_list::<D, LegacyWireReply, MAX_REPLIES_PER_THREAD>(deserializer)
}

fn read_legacy_comments<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec<LegacyWireComment>, D::Error> {
    bounded_objects::<D, LegacyWireComment, MAX_THREADS>(deserializer)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyEnvelope {
    version: u32,
    #[serde(deserialize_with = "read_legacy_comments")]
    comments: Vec<LegacyWireComment>,
}

#[derive(Deserialize)]
#[serde(transparent)]
struct LegacyBare(#[serde(deserialize_with = "read_legacy_comments")] Vec<LegacyWireComment>);

impl From<LegacyWireComment> for LegacyComment {
    fn from(value: LegacyWireComment) -> Self {
        Self {
            file: value.file,
            start: value.start,
            end: value.end,
            quote: value.quote,
            text: value.text,
            resolved: value.resolved,
            replies: value.replies.into_iter().map(LegacyReply::from).collect(),
            suggestion: value.suggestion,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodedPacket {
    V2(ExchangePacket),
    Legacy(Vec<LegacyComment>),
}

/// Decode a bounded UTF-8 packet. The preliminary header selects a concrete strict
/// deserializer; never round-trip through serde_json::Value (which loses duplicate keys).
/// The full v2/legacy types reject duplicate and unknown fields, including nested fields.
pub fn decode(bytes: &[u8]) -> CodecResult<DecodedPacket> {
    if bytes.len() > MAX_PACKET_BYTES {
        return Err(CodecError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| CodecError::Invalid("packet must contain valid UTF-8"))?;
    if text.trim_start_matches(|ch: char| ch.is_ascii_whitespace()).starts_with('[') {
        let legacy: LegacyBare = serde_json::from_str(text)?;
        return decode_legacy(legacy.0);
    }
    #[derive(Deserialize)]
    struct Header {
        version: u32,
        format: Option<String>,
    }
    let Object(header): Object<Header> = serde_json::from_str(text)?;
    match (header.version, header.format.as_deref()) {
        (VERSION, Some(FORMAT)) => {
            let Object(packet): Object<ExchangePacket> = serde_json::from_str(text)?;
            validate_packet(&packet)?;
            Ok(DecodedPacket::V2(packet))
        }
        (1, None) => {
            let Object(legacy): Object<LegacyEnvelope> = serde_json::from_str(text)?;
            require(legacy.version == 1, "unsupported legacy version")?;
            decode_legacy(legacy.comments)
        }
        _ => Err(CodecError::Invalid("unsupported review exchange format or version")),
    }
}

fn decode_legacy(comments: Vec<LegacyWireComment>) -> CodecResult<DecodedPacket> {
    let comments: Vec<_> = comments.into_iter().map(LegacyComment::from).collect();
    validate_legacy(&comments)?;
    Ok(DecodedPacket::Legacy(comments))
}

// Bound serialized output as well as input, even when called with a hand-built typed
// value. The writer is memory-only; a partial serialization is never returned.
struct BoundedOutput {
    bytes: Vec<u8>,
    limit_hit: bool,
}
impl io::Write for BoundedOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.bytes.len().saturating_add(bytes.len()) > MAX_PACKET_BYTES {
            self.limit_hit = true;
            return Err(io::Error::other("review exchange output exceeds the size limit"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn encode_bounded(value: &impl Serialize) -> CodecResult<Vec<u8>> {
    let mut output = BoundedOutput { bytes: Vec::new(), limit_hit: false };
    let result = serde_json::to_writer(&mut output, value);
    if output.limit_hit {
        return Err(CodecError::TooLarge);
    }
    result?;
    Ok(output.bytes)
}

/// Encode only a complete, validated v2 packet. Ordering of wire arrays is not identity;
/// canonical fingerprints are independent of array order and JSON formatting.
pub fn encode_v2(packet: &ExchangePacket) -> CodecResult<Vec<u8>> {
    let bytes = encode_bounded(packet)?;
    validate_packet(packet)?;
    Ok(bytes)
}

/// Encode a representable legacy v1 compatibility packet, without local decisions.
/// The future UI, not this codec, must obtain approval for the lossy projection.
pub fn encode_legacy(comments: &[LegacyComment]) -> CodecResult<Vec<u8>> {
    #[derive(Serialize)]
    struct Output<'a> {
        version: u32,
        comments: &'a [LegacyComment],
    }
    let bytes = encode_bounded(&Output { version: 1, comments })?;
    validate_legacy(comments)?;
    Ok(bytes)
}

fn lowercase_hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn validate_id(value: &str) -> CodecResult<()> {
    require(lowercase_hex(value, 32), "identifier must contain 32 lowercase hexadecimal digits")
}

pub(crate) fn validate_digest(value: &str) -> CodecResult<()> {
    require(lowercase_hex(value, 64), "fingerprint must contain 64 lowercase hexadecimal digits")
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    text
}

/// Generate one opaque 128-bit ID with the approved OS randomness primitive. Callers
/// must still check for collision in their local scope; no identity or trust is implied.
pub fn new_id() -> CodecResult<String> {
    let mut raw = [0; 16];
    getrandom::fill(&mut raw).map_err(|error| CodecError::Entropy(error.to_string()))?;
    Ok(hex(&raw))
}

fn device_name(component: &str) -> bool {
    // Reject extension forms and an alias padded before its extension, not just the
    // bare spelling. Do not case-fold a usable path or repair a rejected component.
    let stem = component.split('.').next().unwrap_or_default().trim_end_matches(' ').to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|digit| matches!(digit, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
        })
}

/// Validate the literal portable spelling, not Path::components() (which may normalize
/// empty and dot components). No I/O, case folding, normalization, URL decode or repair.
pub fn validate_path(path: &str) -> CodecResult<()> {
    require(!path.is_empty() && path.len() <= MAX_PATH_BYTES, "invalid portable path length")?;
    let mut count = 0;
    for component in path.split('/') {
        count += 1;
        require(
            count <= MAX_PATH_COMPONENTS
                && !component.is_empty()
                && component != "."
                && component != ".."
                && !component.ends_with([' ', '.'])
                && !component.chars().any(|ch| ch.is_control() || matches!(ch, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'))
                && !device_name(component),
            "unsafe or ambiguous project-relative path",
        )?;
    }
    Ok(())
}

fn validate_v2_path(path: &str) -> CodecResult<()> {
    validate_path(path)?;
    // This initial exchange version is limited to supported project sources; an
    // actual indexed regular-file check is the caller's separate responsibility.
    let kind = pho_typeset_project::FileKind::from_path(std::path::Path::new(path));
    use pho_typeset_project::FileKind;
    require(
        matches!(kind, FileKind::Tex | FileKind::Typst | FileKind::Bib | FileKind::Class | FileKind::Style),
        "unsupported source kind for v2 review exchange",
    )
}

pub(crate) fn validate_text(text: &str) -> CodecResult<()> {
    require(
        text.len() <= 4 * MAX_TEXT_CHARS && text.chars().take(MAX_TEXT_CHARS + 1).count() <= MAX_TEXT_CHARS,
        "review text exceeds its character limit",
    )
}

pub(crate) fn validate_body(text: &str) -> CodecResult<()> {
    validate_text(text)?;
    require(!text.trim().is_empty(), "review body must not be blank")
}

pub(crate) fn validate_range(start: u64, end: u64, quote: &str) -> CodecResult<()> {
    validate_text(quote)?;
    require(
        !quote.is_empty()
            && end <= MAX_SOURCE_BYTES
            && end.checked_sub(start) == Some(quote.chars().count() as u64)
            && start.checked_add(quote.len() as u64).is_some_and(|minimum| minimum <= MAX_SOURCE_BYTES),
        "invalid Unicode scalar anchor range",
    )
}

pub(crate) fn validate_anchor(anchor: &Anchor) -> CodecResult<()> {
    validate_v2_path(&anchor.path)?;
    validate_range(anchor.start_char, anchor.end_char, &anchor.quote)?;
    if let Some(digest) = &anchor.source_sha256 {
        validate_digest(digest)?;
    }
    Ok(())
}

pub(crate) fn validate_source(source: &SourceVersion) -> CodecResult<()> {
    validate_v2_path(&source.path)?;
    require(source.byte_len <= MAX_SOURCE_BYTES, "source version exceeds the byte limit")?;
    validate_digest(&source.sha256)
}

/// SHA-256 of exact supplied bytes (not normalized display text). A digest is a version
/// fingerprint, not authentication or permission to read, edit or publish a file.
pub fn source_digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

struct Frame(Sha256);
impl Frame {
    fn domain(domain: &str) -> Self {
        let mut frame = Self(Sha256::new());
        frame.string(domain);
        frame
    }

    fn unsigned(&mut self, value: u64) {
        self.0.update(value.to_be_bytes());
    }

    fn string(&mut self, value: &str) {
        self.unsigned(value.len() as u64);
        self.0.update(value.as_bytes());
    }

    fn optional(&mut self, value: Option<&str>) {
        match value {
            None => self.0.update([0]),
            Some(value) => {
                self.0.update([1]);
                self.string(value);
            }
        }
    }

    fn optional_unsigned(&mut self, value: Option<u64>) {
        match value {
            None => self.0.update([0]),
            Some(value) => {
                self.0.update([1]);
                self.unsigned(value);
            }
        }
    }

    fn finish(self) -> String {
        hex(&self.0.finalize())
    }
}

/// Canonical fingerprints use the normative typed binary framing, never serialized JSON.
pub fn manifest_digest(sources: &[SourceVersion]) -> String {
    let mut sorted: Vec<_> = sources.iter().collect();
    sorted.sort_unstable_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()).then_with(|| a.sha256.as_bytes().cmp(b.sha256.as_bytes())));
    let mut frame = Frame::domain("PHO-REVIEW-SOURCES/2");
    frame.unsigned(sorted.len() as u64);
    for source in sorted {
        frame.string(&source.path);
        frame.unsigned(source.byte_len);
        frame.string(&source.sha256);
    }
    frame.finish()
}

pub fn thread_revision(series_id: &str, thread: &Thread) -> String {
    let mut frame = Frame::domain("PHO-REVIEW-THREAD/2");
    frame.string(series_id);
    frame.string(&thread.thread_id);
    frame.optional(thread.base_revision.as_deref());
    frame.string(&thread.anchor.path);
    frame.optional(thread.anchor.source_sha256.as_deref());
    frame.unsigned(thread.anchor.start_char);
    frame.unsigned(thread.anchor.end_char);
    frame.string(&thread.anchor.quote);
    frame.string(&thread.body);
    frame.optional(thread.proposal.as_deref());
    frame.string(thread.status.wire());
    frame.finish()
}

pub fn reply_revision(series_id: &str, thread_id: &str, reply: &Reply) -> String {
    let mut frame = Frame::domain("PHO-REVIEW-REPLY/2");
    frame.string(series_id);
    frame.string(thread_id);
    frame.string(&reply.reply_id);
    frame.optional(reply.base_revision.as_deref());
    frame.optional(reply.parent_reply_id.as_deref());
    frame.unsigned(reply.order_hint);
    frame.string(&reply.body);
    frame.finish()
}

pub fn payload_digest(packet: &ExchangePacket) -> String {
    let mut frame = Frame::domain("PHO-REVIEW-PACKET/2");
    frame.string(&packet.series_id);
    frame.string(&packet.exchange_id);
    frame.optional(packet.previous_exchange_id.as_deref());
    frame.string(&packet.manifest_sha256);
    let mut threads: Vec<_> = packet.threads.iter().collect();
    threads.sort_unstable_by(|a, b| a.thread_id.as_bytes().cmp(b.thread_id.as_bytes()));
    frame.unsigned(threads.len() as u64);
    for thread in threads {
        frame.string(&thread.thread_id);
        frame.string(&thread.revision);
        let mut replies: Vec<_> = thread.replies.iter().collect();
        replies.sort_unstable_by(|a, b| a.reply_id.as_bytes().cmp(b.reply_id.as_bytes()));
        frame.unsigned(replies.len() as u64);
        for reply in replies {
            frame.string(&reply.reply_id);
            frame.string(&reply.revision);
        }
    }
    frame.finish()
}

pub fn legacy_digest(comment: &LegacyComment) -> String {
    let mut frame = Frame::domain("PHO-REVIEW-LEGACY/1");
    frame.string(&comment.file);
    frame.unsigned(comment.start);
    frame.unsigned(comment.end);
    frame.string(&comment.quote);
    frame.string(&comment.text);
    frame.optional(comment.suggestion.as_deref());
    frame.string(if comment.resolved { "resolved" } else { "open" });
    frame.unsigned(comment.replies.len() as u64);
    for reply in &comment.replies {
        frame.optional_unsigned(reply.parent);
        frame.string(&reply.text);
    }
    frame.finish()
}

pub(crate) fn validate_revision(revision: &str, base: Option<&str>) -> CodecResult<()> {
    validate_digest(revision)?;
    if let Some(base) = base {
        validate_digest(base)?;
        require(base != revision, "a revision cannot name itself as its base")?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entity<'a> {
    Thread(&'a str),
    Reply(&'a str, &'a str),
}

fn check_base_owner(revisions: &HashMap<&str, Entity<'_>>, base: Option<&str>, owner: Entity<'_>) -> CodecResult<()> {
    // Each packet carries at most one revision per entity, so a known base would be
    // either self (rejected above) or another entity. Unknown bases are not trusted
    // as succession; the future local planner must check stored lineage and cycles.
    require(base.and_then(|base| revisions.get(base)).is_none_or(|known| *known == owner), "base revision belongs to a different entity")
}

fn validate_reply_tree(replies: &[Reply]) -> CodecResult<()> {
    let by_id: HashMap<_, _> = replies.iter().map(|reply| (reply.reply_id.as_str(), reply)).collect();
    require(by_id.len() == replies.len(), "duplicate reply identifier")?;
    for reply in replies {
        let mut current = reply;
        let mut depth = 0;
        while let Some(parent) = current.parent_reply_id.as_deref() {
            require(depth < MAX_REPLY_DEPTH, "reply nesting exceeds the depth limit or contains a cycle")?;
            current = by_id.get(parent).copied().ok_or(CodecError::Invalid("reply parent is outside its thread"))?;
            depth += 1;
        }
    }
    Ok(())
}

/// Validate semantic limits, graphs and canonical fingerprints. Use decode/encode_v2
/// for the additional strict wire shape and byte-size boundary. A valid packet is
/// still untrusted metadata; it does not identify a project or reviewer.
pub fn validate_packet(packet: &ExchangePacket) -> CodecResult<()> {
    require(packet.format == FORMAT && packet.version == VERSION, "unsupported review exchange format or version")?;
    require(packet.threads.len() <= MAX_THREADS && packet.source_versions.len() <= MAX_SOURCE_VERSIONS, "review exchange exceeds its record limit")?;
    validate_id(&packet.series_id)?;
    validate_id(&packet.exchange_id)?;
    if let Some(previous) = packet.previous_exchange_id.as_deref() {
        validate_id(previous)?;
        require(previous != packet.exchange_id, "an exchange cannot name itself as its predecessor")?;
    }
    validate_digest(&packet.manifest_sha256)?;
    validate_digest(&packet.payload_sha256)?;
    let mut sources = HashMap::new();
    for source in &packet.source_versions {
        validate_source(source)?;
        require(sources.insert((source.path.as_str(), source.sha256.as_str()), source.byte_len).is_none(), "duplicate source version")?;
    }
    let mut referenced = HashSet::new();
    let mut thread_ids = HashSet::new();
    let mut reply_ids = HashSet::new();
    let mut revisions = HashMap::new();
    let mut total_replies = 0_usize;
    for thread in &packet.threads {
        validate_id(&thread.thread_id)?;
        require(thread_ids.insert(thread.thread_id.as_str()), "duplicate thread identifier")?;
        validate_revision(&thread.revision, thread.base_revision.as_deref())?;
        validate_anchor(&thread.anchor)?;
        validate_body(&thread.body)?;
        if let Some(proposal) = &thread.proposal {
            validate_text(proposal)?;
        }
        if let Some(digest) = &thread.anchor.source_sha256 {
            let tuple = (thread.anchor.path.as_str(), digest.as_str());
            let byte_len = sources.get(&tuple).ok_or(CodecError::Invalid("anchor does not reference a declared source version"))?;
            require(
                thread.anchor.start_char.checked_add(thread.anchor.quote.len() as u64).is_some_and(|minimum| minimum <= *byte_len),
                "anchor cannot fit in its declared source bytes",
            )?;
            referenced.insert(tuple);
        }
        require(revisions.insert(thread.revision.as_str(), Entity::Thread(&thread.thread_id)).is_none(), "revision reused by more than one entity")?;
        require(thread.replies.len() <= MAX_REPLIES_PER_THREAD, "thread exceeds its reply limit")?;
        total_replies += thread.replies.len();
        require(total_replies <= MAX_REPLIES, "packet exceeds its aggregate reply limit")?;
        for reply in &thread.replies {
            validate_id(&reply.reply_id)?;
            require(reply_ids.insert(reply.reply_id.as_str()), "duplicate reply identifier in series")?;
            if let Some(parent) = reply.parent_reply_id.as_deref() {
                validate_id(parent)?;
                require(parent != reply.reply_id, "reply cannot be its own parent")?;
            }
            validate_revision(&reply.revision, reply.base_revision.as_deref())?;
            validate_body(&reply.body)?;
            require(
                revisions.insert(reply.revision.as_str(), Entity::Reply(&thread.thread_id, &reply.reply_id)).is_none(),
                "revision reused by more than one entity",
            )?;
            require(reply_revision(&packet.series_id, &thread.thread_id, reply) == reply.revision, "reply revision fingerprint mismatch")?;
        }
        validate_reply_tree(&thread.replies)?;
        require(thread_revision(&packet.series_id, thread) == thread.revision, "thread revision fingerprint mismatch")?;
    }
    require(referenced.len() == sources.len(), "manifest contains an unreferenced source version")?;
    for thread in &packet.threads {
        check_base_owner(&revisions, thread.base_revision.as_deref(), Entity::Thread(&thread.thread_id))?;
        for reply in &thread.replies {
            check_base_owner(&revisions, reply.base_revision.as_deref(), Entity::Reply(&thread.thread_id, &reply.reply_id))?;
        }
    }
    require(manifest_digest(&packet.source_versions) == packet.manifest_sha256, "manifest fingerprint mismatch")?;
    require(payload_digest(packet) == packet.payload_sha256, "packet fingerprint mismatch")
}

pub(crate) fn validate_legacy(comments: &[LegacyComment]) -> CodecResult<()> {
    require(comments.len() <= MAX_THREADS, "legacy exchange exceeds its comment limit")?;
    let mut fingerprints = HashSet::new();
    let mut total_replies = 0_usize;
    for comment in comments {
        validate_path(&comment.file)?;
        validate_range(comment.start, comment.end, &comment.quote)?;
        validate_body(&comment.text)?;
        if let Some(proposal) = &comment.suggestion {
            validate_text(proposal)?;
        }
        require(comment.replies.len() <= MAX_REPLIES_PER_THREAD, "legacy comment exceeds its reply limit")?;
        total_replies += comment.replies.len();
        require(total_replies <= MAX_REPLIES, "legacy packet exceeds its aggregate reply limit")?;
        let mut depths = Vec::with_capacity(comment.replies.len());
        for reply in &comment.replies {
            validate_body(&reply.text)?;
            let depth = match reply.parent {
                None => 0,
                Some(parent) => {
                    let parent = usize::try_from(parent).map_err(|_| CodecError::Invalid("invalid legacy reply parent"))?;
                    depths.get(parent).copied().ok_or(CodecError::Invalid("legacy reply parent is missing, forward or cyclic"))? + 1
                }
            };
            require(depth <= MAX_REPLY_DEPTH, "legacy reply nesting exceeds the depth limit")?;
            depths.push(depth);
        }
        require(fingerprints.insert(legacy_digest(comment)), "ambiguous duplicate complete legacy record")?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorMatch {
    Detached,
    Invalid,
    ChangedVersion,
    Ambiguous,
    Exact,
}

/// Check an already obtained UTF-8 sample, without reading a path or moving an anchor.
/// The caller must separately ensure that the sample is current/guarded and belongs
/// to the selected indexed source; an exact version and unique quote are not authority.
pub fn match_anchor(anchor: &Anchor, version: Option<&SourceVersion>, text: &str) -> AnchorMatch {
    if validate_anchor(anchor).is_err() || text.len() as u64 > MAX_SOURCE_BYTES {
        return AnchorMatch::Invalid;
    }
    let Some(digest) = anchor.source_sha256.as_deref() else { return AnchorMatch::Detached };
    let Some(version) = version else { return AnchorMatch::Invalid };
    if validate_source(version).is_err() || version.path != anchor.path || version.sha256 != digest {
        return AnchorMatch::Invalid;
    }
    if version.byte_len != text.len() as u64 || source_digest(text.as_bytes()) != digest {
        return AnchorMatch::ChangedVersion;
    }
    match_sample_range(anchor.start_char, anchor.end_char, &anchor.quote, text)
}

/// The same exact scalar/unique quote check for a supplied local-only sample. The
/// caller separately checks the literal source path/version; no relocation or I/O.
pub(crate) fn match_sample_range(start: u64, end: u64, quote: &str, text: &str) -> AnchorMatch {
    if validate_range(start, end, quote).is_err() || text.len() as u64 > MAX_SOURCE_BYTES || end > text.chars().count() as u64 {
        return AnchorMatch::Invalid;
    }
    let byte_at = |index| text.char_indices().nth(index as usize).map_or(text.len(), |(byte, _)| byte);
    let begin = byte_at(start);
    let end = byte_at(end);
    if text.get(begin..end) != Some(quote) {
        return AnchorMatch::Invalid;
    }
    let Some(first) = text[begin..].chars().next() else { return AnchorMatch::Invalid };
    if text.find(quote) != Some(begin) || text[begin + first.len_utf8()..].contains(quote) {
        return AnchorMatch::Ambiguous;
    }
    AnchorMatch::Exact
}

#[cfg(test)]
mod tests;
