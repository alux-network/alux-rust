use alux_ext::ext;
use aluxweb_encoding::PercentAlg;

/// Derives the segments of a path a site could hold.
#[ext(name = WebrootPathsExt)]
pub impl<This> This
where
    This: PercentAlg,
{
    /// Returns the segments of a path a site could hold, with `%XX` escapes decoded and empty
    /// ones dropped; nothing, when a segment begins with a dot (`.`, `..`, `.env`) or holds a
    /// backslash or a nul, or the path is not UTF-8 once decoded.
    fn webroot_segments(&self, path: &str) -> Option<Vec<String>> {
        let decoded = String::from_utf8(self.percent_decode(path)).ok()?;
        decoded
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(|segment| {
                let held = !segment.starts_with('.') && !segment.contains(['\\', '\0']);
                held.then(|| segment.to_owned())
            })
            .collect()
    }
}
