use crate::WebrootPathsExt as _;
use alux_ext::ext;
use aluxweb_encoding::PercentAlg;

/// Holds a site's files, each at the segments of its path.
pub trait FilesAlg {
    /// A file, as the interpreter reaches it.
    type File;

    /// Returns what the site holds at the segments: never anything outside it.
    fn files_held(&self, segments: &[String]) -> Held<Self::File>;
}

/// Says how a site answers beyond its files.
pub trait WebrootAlg {
    /// Returns the segments of a single-page app's entry point, which answers every page a person
    /// navigates to that names no file, and draws it itself; nothing, for a site of pages.
    fn webroot_entry(&self) -> Option<Vec<String>>;

    /// Tells whether the site leaves the path to whatever it is composed with, such as an API
    /// beside it, answering nothing there.
    fn webroot_leaves(&self, segments: &[String]) -> bool;

    /// Returns the name of the page a directory is answered with, such as `index.html`.
    fn webroot_index(&self) -> &str;
}

/// Names the media type a file is sent as, by the extension of its name.
pub trait MediaTypesAlg {
    /// A media type, as the interpreter sends it.
    type MediaType;

    /// Returns the media type the extension, in lower case, says; arbitrary bytes for one that
    /// says none.
    fn media_type_of(&self, extension: &str) -> Self::MediaType;
}

/// Derives what a site answers to a request.
#[ext(name = WebrootExt)]
pub impl<This, File, MediaType> This
where
    This: FilesAlg<File = File> + WebrootAlg + MediaTypesAlg<MediaType = MediaType> + PercentAlg,
{
    /// Answers a request that reads: with the file the path names, or the `index.html` of the
    /// directory it names; for a page a person navigates to, or `/`, that names neither, with the
    /// entry point of a single-page app. A path no site could hold is malformed. The site has
    /// nothing to say to anything else: a request that does not read, a path it leaves to others,
    /// or one it holds nothing at.
    fn webroot_answer(&self, asked: &Asked<'_>) -> WebrootAnswer<File, MediaType> {
        if !asked.reading {
            return WebrootAnswer::Absent;
        }
        let Some(segments) = self.webroot_segments(asked.path) else { return WebrootAnswer::Malformed };
        if self.webroot_leaves(&segments) {
            return WebrootAnswer::Absent;
        }
        if let Some(found) = self.webroot_page(&segments) {
            return found;
        }
        match self.webroot_entry() {
            Some(entry) if asked.navigates || segments.is_empty() => {
                self.webroot_file(&entry).unwrap_or(WebrootAnswer::Absent)
            }
            _ => WebrootAnswer::Absent,
        }
    }

    /// Answers with the file the segments name, or the `index.html` of the directory they name.
    fn webroot_page(&self, segments: &[String]) -> Option<WebrootAnswer<File, MediaType>> {
        match self.files_held(segments) {
            Held::File(file) => Some(self.webroot_found(file, segments)),
            Held::Directory => self.webroot_file(&[segments, &[self.webroot_index().to_owned()]].concat()),
            Held::Nothing => None,
        }
    }

    /// Answers with the file the segments name, when it is one.
    fn webroot_file(&self, segments: &[String]) -> Option<WebrootAnswer<File, MediaType>> {
        match self.files_held(segments) {
            Held::File(file) => Some(self.webroot_found(file, segments)),
            Held::Directory | Held::Nothing => None,
        }
    }

    /// Answers with the file, as the media type its name says.
    fn webroot_found(&self, file: File, segments: &[String]) -> WebrootAnswer<File, MediaType> {
        let name = segments.last().map_or_else(|| self.webroot_index(), String::as_str);
        WebrootAnswer::Found { file, media_type: self.webroot_media_type(name) }
    }

    /// Returns the media type a file's name says by its extension, in any case.
    fn webroot_media_type(&self, name: &str) -> MediaType {
        let extension = name.rsplit_once('.').map(|(_, extension)| extension).unwrap_or_default();
        self.media_type_of(&extension.to_ascii_lowercase())
    }
}

/// A request as a site reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked<'a> {
    /// Whether it only reads (`GET` or `HEAD`); a site answers nothing else.
    pub reading: bool,
    /// The path it names, `%XX` escapes and all.
    pub path: &'a str,
    /// Whether a person is navigating to a page, rather than a program fetching.
    pub navigates: bool,
}

/// What a site holds at a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held<File> {
    /// A file.
    File(File),
    /// A directory, whose page is its `index.html`.
    Directory,
    /// Nothing.
    Nothing,
}

/// What a site answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebrootAnswer<File, MediaType> {
    /// The file, sent as the media type its name says.
    Found {
        /// The file.
        file: File,
        /// Its media type.
        media_type: MediaType,
    },
    /// The path names nothing a site could hold: a `.` or `..` segment, a name beginning with a
    /// dot, a backslash, a nul, or an escape that is not UTF-8.
    Malformed,
    /// The site has nothing to say: whatever it is composed with answers instead, or nothing does.
    Absent,
}
