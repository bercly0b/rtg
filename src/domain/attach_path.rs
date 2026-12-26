//! A path typed into the file picker: the directory it names and what that
//! directory holds.

use std::path::{is_separator, Path, MAIN_SEPARATOR};

use super::file_picker_state::FileEntry;

/// A file picker query that is a path: `dir` ends with a separator, `filter`
/// is what follows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathQuery {
    pub dir: String,
    pub filter: String,
}

impl PathQuery {
    /// Reads `query` as a path when it starts with `/` or `~/`, or is
    /// absolute by the rules of the system; `None` leaves it a plain filter.
    /// Spaces around it and one pair of quotes around all of it are dropped:
    /// that is how terminals paste a dragged file. `~` stands for `home`.
    pub fn parse(query: &str, home: Option<&str>) -> Option<Self> {
        let typed = unquoted(query.trim());
        let path = match typed.strip_prefix('~') {
            Some(rest) if rest.starts_with(is_separator) => format!("{}{rest}", home?),
            _ if typed.starts_with('/') || Path::new(typed).is_absolute() => typed.to_owned(),
            _ => return None,
        };
        let filter_start = path.rfind(is_separator)? + 1;
        Some(Self {
            dir: path[..filter_start].to_owned(),
            filter: path[filter_start..].to_owned(),
        })
    }

    /// The whole path as a directory, for when `filter` names one.
    pub fn whole_as_dir(&self) -> String {
        format!("{}{}{MAIN_SEPARATOR}", self.dir, self.filter)
    }
}

fn unquoted(text: &str) -> &str {
    ['\'', '"']
        .into_iter()
        .find_map(|quote| text.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(text)
}

/// A file directly in a directory read for the file picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirFile {
    pub entry: FileEntry,
    /// A link to a file rather than a file.
    pub is_link: bool,
    pub is_hidden: bool,
}

impl DirFile {
    fn name(&self) -> &str {
        Path::new(&self.entry.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
    }
}

/// What is directly in a directory: its files, links to files included, and
/// the names of its directories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirContents {
    pub files: Vec<DirFile>,
    pub subdirs: Vec<String>,
}

impl DirContents {
    /// Indices of the files to show for `filter`. A file named in full is
    /// shown alone, whatever it is. Otherwise the plain files whose name
    /// contains `filter`, ignoring case; hidden ones only for a filter that
    /// starts with a dot.
    pub fn matching(&self, filter: &str) -> Vec<usize> {
        if let Some(named) = self.files.iter().position(|file| file.name() == filter) {
            return vec![named];
        }
        let needle = filter.to_lowercase();
        let with_hidden = filter.starts_with('.');
        self.files
            .iter()
            .enumerate()
            .filter(|(_, file)| {
                !file.is_link
                    && (with_hidden || !file.is_hidden)
                    && file.name().to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirReadError {
    NotFound,
    PermissionDenied,
}

/// How far the reading of a typed directory has got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirListing {
    Reading,
    Read(DirContents),
    Failed(DirReadError),
}

/// The directory the file picker shows while its query is a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypedDir {
    pub(super) dir: String,
    pub(super) listing: DirListing,
    /// The directory this one was found in by its name, kept so that typing
    /// past the name does not read it again.
    parent: Option<Box<TypedDir>>,
}

/// Whether two typed directories are one, whichever separator ends them.
fn same_dir(a: &str, b: &str) -> bool {
    a.trim_end_matches(is_separator) == b.trim_end_matches(is_separator)
}

impl TypedDir {
    fn reading(dir: String, parent: Option<Self>) -> Self {
        Self {
            dir,
            listing: DirListing::Reading,
            parent: parent.map(Box::new),
        }
    }

    fn has_subdir(&self, name: &str) -> bool {
        matches!(&self.listing, DirListing::Read(contents) if contents.subdirs.iter().any(|subdir| subdir == name))
    }

    /// The directory to show for `query` after `shown`: `shown` itself while
    /// it still answers the query, a directory yet to be read otherwise.
    pub(super) fn for_query(shown: Option<Self>, query: &PathQuery) -> Self {
        let whole = query.whole_as_dir();
        let mut shown = match shown {
            Some(shown) if !query.filter.is_empty() && shown.dir == whole => return shown,
            Some(shown) if same_dir(&shown.dir, &query.dir) => shown,
            Some(Self {
                parent: Some(parent),
                ..
            }) if parent.dir == query.dir => *parent,
            _ => return Self::reading(query.dir.clone(), None),
        };
        if shown.has_subdir(&query.filter) {
            shown.parent = None;
            return Self::reading(whole, Some(shown));
        }
        shown
    }

    /// Indices of the files to show for `query`, empty until the directory
    /// is read.
    pub(super) fn matching(&self, query: &PathQuery) -> Vec<usize> {
        let DirListing::Read(contents) = &self.listing else {
            return Vec::new();
        };
        // A directory named in full shows all of its files.
        contents.matching(if same_dir(&self.dir, &query.dir) {
            &query.filter
        } else {
            ""
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(query: &str) -> Option<(String, String)> {
        PathQuery::parse(query, Some("/home/me")).map(|path| (path.dir, path.filter))
    }

    fn path(dir: &str, filter: &str) -> Option<(String, String)> {
        Some((dir.to_owned(), filter.to_owned()))
    }

    #[test]
    fn a_query_starting_with_a_slash_is_a_path() {
        assert_eq!(parsed("/"), path("/", ""));
        assert_eq!(parsed("/tmp/"), path("/tmp/", ""));
        assert_eq!(parsed("/tmp/rep"), path("/tmp/", "rep"));
    }

    #[test]
    fn a_tilde_before_a_separator_is_the_home_directory() {
        assert_eq!(parsed("~/"), path("/home/me/", ""));
        assert_eq!(
            parsed("~/Downloads/rep"),
            path("/home/me/Downloads/", "rep")
        );
        assert_eq!(PathQuery::parse("~/x", None), None);
    }

    #[test]
    fn other_queries_stay_filters() {
        for query in ["", "report", "./file", "file.txt", "~", "~bob/file", "a/b"] {
            assert_eq!(parsed(query), None, "{query}");
        }
    }

    #[test]
    fn spaces_around_and_one_pair_of_quotes_are_dropped() {
        assert_eq!(parsed("  /tmp/a b  "), path("/tmp/", "a b"));
        assert_eq!(parsed("'/tmp/my file.pdf' "), path("/tmp/", "my file.pdf"));
        assert_eq!(
            parsed("\"~/my file.pdf\""),
            path("/home/me/", "my file.pdf")
        );
        assert_eq!(parsed("'/tmp/half"), None);
        assert_eq!(parsed("''/tmp/a''"), None);
    }

    // On Windows the backslash is a separator.
    #[cfg(not(windows))]
    #[test]
    fn an_escaped_space_is_taken_as_typed() {
        assert_eq!(parsed(r"/tmp/my\ file"), path("/tmp/", r"my\ file"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_paths_are_absolute_by_the_rules_of_the_system() {
        let home = Some(r"C:\Users\me");
        let parsed = |query| PathQuery::parse(query, home).map(|path| (path.dir, path.filter));

        assert_eq!(parsed(r"C:\tmp\rep"), path(r"C:\tmp\", "rep"));
        assert_eq!(parsed("C:/tmp/rep"), path("C:/tmp/", "rep"));
        assert_eq!(
            parsed(r"\\server\share\rep"),
            path(r"\\server\share\", "rep")
        );
        assert_eq!(parsed(r"~\Downloads\"), path(r"C:\Users\me\Downloads\", ""));
        assert_eq!(parsed("C:rep"), None);
    }
}
