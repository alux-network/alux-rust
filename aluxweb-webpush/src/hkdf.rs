use crate::HmacSha256Alg;
use alux_ext::ext;

/// Derives HKDF (RFC 5869) with SHA-256 from HMAC.
#[ext(name = HkdfExt)]
pub impl<This> This
where
    This: HmacSha256Alg,
{
    /// Extracts a pseudorandom key from the input keying material and the salt.
    fn hkdf_extract(&self, salt: &[u8], ikm: &[u8]) -> [u8; 32] {
        self.hmac_sha256(salt, &[ikm])
    }

    /// Expands a pseudorandom key into `N` bytes for the info, `N` being at most one block.
    fn hkdf_expand<const N: usize>(&self, prk: &[u8; 32], info: &[u8]) -> [u8; N] {
        let block = self.hmac_sha256(prk, &[info, &[1]]);
        let mut output = [0; N];
        output.copy_from_slice(&block[..N]);
        output
    }
}
