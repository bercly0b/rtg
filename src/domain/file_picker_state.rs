use super::attach_path::{DirContents, DirListing, DirReadError, PathQuery, TypedDir};

/// A local file offered by the file picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    pub modified_unix_s: i64,
}

/// How far the file list command has got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileListing {
    Running,
    Finished,
    /// The command could not list files; the text says why.
    Failed(String),
}

/// The file picker: the files named by one run of the file list command,
/// newest first, narrowed by the query the user types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePickerState {
    listing_id: u64,
    /// The home directory, shown as `~` in paths.
    home: Option<String>,
    listing: FileListing,
    query: String,
    entries: Vec<FileEntry>,
    /// The directory shown instead of `entries` while `query` is a path.
    typed_dir: Option<TypedDir>,
    /// Indices of the files matching `query`: into the files of `typed_dir`
    /// once it is read, into `entries` without one.
    visible: Vec<usize>,
    /// Index into `visible`.
    selected: usize,
}

impl FilePickerState {
    /// `listing_id` tells this picker's run of the file list command from
    /// the runs of pickers opened before it; `home` is the home directory.
    pub fn new(listing_id: u64, home: Option<String>) -> Self {
        Self {
            listing_id,
            home,
            listing: FileListing::Running,
            query: String::new(),
            entries: Vec::new(),
            typed_dir: None,
            visible: Vec::new(),
            selected: 0,
        }
    }

    pub fn listing_id(&self) -> u64 {
        self.listing_id
    }

    pub fn listing(&self) -> &FileListing {
        &self.listing
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn visible_len(&self) -> usize {
        self.visible.len()
    }

    /// The `index`-th file matching the query.
    pub fn visible_entry(&self, index: usize) -> Option<&FileEntry> {
        self.visible.get(index).map(|&i| self.shown_entry(i))
    }

    fn shown_entry(&self, i: usize) -> &FileEntry {
        match &self.typed_dir {
            Some(TypedDir {
                listing: DirListing::Read(contents),
                ..
            }) => &contents.files[i].entry,
            _ => &self.entries[i],
        }
    }

    /// How far the reading of the typed directory has got; `None` while the
    /// query is not a path.
    pub fn dir_listing(&self) -> Option<&DirListing> {
        self.typed_dir.as_ref().map(|typed| &typed.listing)
    }

    /// The typed directory whose contents the picker is waiting for.
    pub fn dir_being_read(&self) -> Option<&str> {
        self.typed_dir
            .as_ref()
            .filter(|typed| typed.listing == DirListing::Reading)
            .map(|typed| typed.dir.as_str())
    }

    /// Takes what reading `dir` gave, unless the query has moved on from it.
    pub fn set_dir_contents(&mut self, dir: &str, result: Result<DirContents, DirReadError>) {
        if self.dir_being_read() != Some(dir) {
            return;
        }
        let listing = match result {
            Ok(mut contents) => {
                contents
                    .files
                    .sort_by(|a, b| newest_first(&a.entry, &b.entry));
                DirListing::Read(contents)
            }
            Err(error) => DirListing::Failed(error),
        };
        self.typed_dir = Some(TypedDir {
            dir: dir.to_owned(),
            listing,
        });
        self.refilter();
        self.selected = 0;
    }

    /// The path as the picker shows it and as the query matches it: with
    /// the home directory shortened to `~`.
    pub fn display_path(&self, entry: &FileEntry) -> String {
        self.home
            .as_deref()
            .and_then(|home| entry.path.strip_prefix(home))
            .filter(|rest| rest.starts_with(std::path::is_separator))
            .map_or_else(|| entry.path.clone(), |rest| format!("~{rest}"))
    }

    pub fn selected_index(&self) -> Option<usize> {
        (!self.visible.is_empty()).then_some(self.selected)
    }

    pub fn selected(&self) -> Option<&FileEntry> {
        self.visible_entry(self.selected)
    }

    /// Adds files the command has named since the last call. The selection
    /// stays on the newest file while the user has not moved it, and follows
    /// the selected file once they have.
    pub fn add_entries(&mut self, entries: Vec<FileEntry>) {
        let followed = (self.selected > 0)
            .then(|| self.selected().map(|entry| entry.path.clone()))
            .flatten();

        self.entries.extend(entries);
        self.entries.sort_by(newest_first);
        // Overlapping directories make a command name a file twice.
        self.entries.dedup_by(|a, b| a.path == b.path);
        self.refilter();

        self.selected = followed
            .and_then(|path| {
                self.visible
                    .iter()
                    .position(|&i| self.shown_entry(i).path == path)
            })
            .unwrap_or(0);
    }

    /// Records that the command has ended, with `error` when it failed.
    pub fn finish(&mut self, error: Option<String>) {
        self.listing = match error {
            Some(error) => FileListing::Failed(error),
            None => FileListing::Finished,
        };
    }

    pub fn insert_char(&mut self, ch: char) {
        self.query.push(ch);
        self.refilter();
        self.selected = 0;
    }

    pub fn delete_char_before(&mut self) {
        if self.query.pop().is_some() {
            self.refilter();
            self.selected = 0;
        }
    }

    pub fn select_next(&mut self) {
        let last = self.visible.len().saturating_sub(1);
        self.selected = (self.selected + 1).min(last);
    }

    pub fn select_previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// A query that is a path shows the files of its directory. Otherwise a
    /// file matches when its displayed path contains every word of the
    /// query, ignoring case.
    fn refilter(&mut self) {
        let shown = self.typed_dir.take();
        if let Some(path) = PathQuery::parse(&self.query, self.home.as_deref()) {
            let typed = TypedDir::for_query(shown, &path);
            self.visible = typed.matching(&path);
            self.typed_dir = Some(typed);
            return;
        }
        let words: Vec<String> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                let path = self.display_path(entry).to_lowercase();
                words.iter().all(|word| path.contains(word))
            })
            .map(|(i, _)| i)
            .collect();
    }
}

fn newest_first(a: &FileEntry, b: &FileEntry) -> std::cmp::Ordering {
    b.modified_unix_s
        .cmp(&a.modified_unix_s)
        .then_with(|| a.path.cmp(&b.path))
}

#[cfg(test)]
mod tests;
