# aluxweb-encoding

`aluxweb-encoding` states how bytes are written as text and read back. [`Base64Alg`] states what base64 means ([RFC 4648](https://www.rfc-editor.org/rfc/rfc4648)): bytes written as text in one of two alphabets, and read back. Standard base64 (section 4) is padded with `=`, as WebSocket keys are written; base64url (section 5) is unpadded, as Web Push keys, VAPID tokens, and WebAuthn credentials are written.

```rust ignore
/// Writes bytes as text and reads them back, in base64 and base64url (RFC 4648).
pub trait Base64Alg {
    /// Writes the bytes in standard, padded base64 (RFC 4648, section 4).
    fn base64_write(&self, bytes: &[u8]) -> String;

    /// Reads standard, padded base64, or `None` when the text is not written in it.
    fn base64_read(&self, text: &str) -> Option<Vec<u8>>;

    /// Writes the bytes in unpadded base64url (RFC 4648, section 5).
    fn base64url_write(&self, bytes: &[u8]) -> String;

    /// Reads unpadded base64url, or `None` when the text is not written in it.
    fn base64url_read(&self, text: &str) -> Option<Vec<u8>>;
}

/// Writes bytes as text that goes in a URL's path or query, or a header, and reads them back:
/// percent-encoding (RFC 3986, section 2.1).
pub trait PercentAlg {
    /// Writes the bytes, each one that is not unreserved (a letter, a digit, or one of `-._~`)
    /// as `%XX`.
    fn percent_encode(&self, bytes: &[u8]) -> String;

    /// Reads the text, each `%XX` as the byte it writes; a `%` not followed by two hex digits is
    /// itself.
    fn percent_decode(&self, text: &str) -> Vec<u8>;
}
```

[`PercentAlg`] states percent-encoding ([RFC 3986, section 2.1](https://www.rfc-editor.org/rfc/rfc3986#section-2.1)): every byte that is not unreserved written `%XX`, as a URL's path and query and some headers carry text, and read back, a `%` not followed by two hex digits being itself.

The laws (`base64_laws()`, `percent_laws()`) hold that each encoding reads back what it writes, that the two base64 alphabets refuse each other's text, and that percent-encoding writes only unreserved letters and escapes. `aluxweb-encoding-plain` interprets both with their alphabets alone. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.
