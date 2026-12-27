//! What Typst can see: one built-in template, the bundled fonts and the page's data. There are no
//! files, packages, system fonts or clock.

use std::path::PathBuf;
use std::sync::LazyLock;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

const TEMPLATE: &str = include_str!("template.typ");

const FONTS: [&[u8]; 8] = [
    include_bytes!("../../fonts/XCharter-Regular.otf"),
    include_bytes!("../../fonts/XCharter-Bold.otf"),
    include_bytes!("../../fonts/XCharter-Italic.otf"),
    include_bytes!("../../fonts/Lato-Regular.ttf"),
    include_bytes!("../../fonts/Lato-Bold.ttf"),
    include_bytes!("../../fonts/Lato-Italic.ttf"),
    // For Devanagari, which the faces above do not have.
    include_bytes!("../../fonts/Mukta-Regular.ttf"),
    include_bytes!("../../fonts/Mukta-Bold.ttf"),
];

/// What every drawing shares, built once.
struct Shared {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    data: FileId,
}

fn file_id(name: &str) -> Result<FileId, String> {
    let path = VirtualPath::new(name).map_err(|e| format!("{e:?}"))?;
    Ok(RootedPath::new(VirtualRoot::Project, path).intern())
}

static SHARED: LazyLock<Result<Shared, String>> = LazyLock::new(|| {
    let fonts: Vec<Font> = FONTS
        .iter()
        .flat_map(|data| Font::iter(Bytes::new(*data)))
        .collect();
    Ok(Shared {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        main: Source::new(file_id("page.typ")?, TEMPLATE.to_owned()),
        data: file_id("data.json")?,
    })
});

struct Paper {
    shared: &'static Shared,
    data: Bytes,
}

impl World for Paper {
    fn library(&self) -> &LazyHash<Library> {
        &self.shared.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.shared.book
    }

    fn main(&self) -> FileId {
        self.shared.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.shared.main.id() {
            Ok(self.shared.main.clone())
        } else {
            Err(FileError::NotFound(PathBuf::new()))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.shared.data {
            Ok(self.data.clone())
        } else {
            Err(FileError::NotFound(PathBuf::new()))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.shared.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// Typesets the template over `data`.
pub(super) fn compile(data: Vec<u8>) -> Result<PagedDocument, String> {
    let shared = SHARED.as_ref().map_err(Clone::clone)?;
    let world = Paper {
        shared,
        data: Bytes::new(data),
    };
    typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|errors| {
            errors
                .iter()
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; ")
        })
}

/// Forgets what Typst remembered and did not use in the last `age` rounds.
pub(super) fn forget(age: usize) {
    comemo::evict(age);
}
