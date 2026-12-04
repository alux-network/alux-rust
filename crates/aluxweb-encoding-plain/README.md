# aluxweb-encoding-plain

`aluxweb-encoding-plain` interprets `aluxweb-encoding` with nothing but its alphabets: `Encoding` writes and reads standard, padded base64 and unpadded base64url (RFC 4648), and percent-encoding (RFC 3986). Its tests hold it, beside an interpretation over the `base64` crate, to every law of `aluxweb-encoding`.

```rust
use aluxweb_encoding::Base64Alg as _;
use aluxweb_encoding_plain::Encoding;

assert_eq!(Encoding.base64_write(b"\xfb\xff"), "+/8=");
assert_eq!(Encoding.base64url_write(b"\xfb\xff"), "-_8");
assert_eq!(Encoding.base64url_read("-_8"), Some(b"\xfb\xff".to_vec()));
```
