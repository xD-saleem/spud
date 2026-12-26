use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

const MAX_RECENT: usize = 5;

fn settings_path() -> Option<PathBuf> {
    let directory = if cfg!(target_os = "windows") {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    };
    directory.map(|directory| directory.join("spud").join("recent.json"))
}

pub fn load() -> Vec<PathBuf> {
    let Some(path) = settings_path() else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    files.truncate(MAX_RECENT);
    files
}

pub fn remember(files: &mut Vec<PathBuf>, path: PathBuf) {
    files.retain(|file| file != &path);
    files.insert(0, path);
    files.truncate(MAX_RECENT);
}

pub fn save(files: &[PathBuf]) -> io::Result<()> {
    let Some(path) = settings_path() else {
        return Ok(());
    };
    write_files(&path, files)
}

fn write_files(path: &Path, files: &[PathBuf]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(files).map_err(io::Error::other)?;
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_a_file_moves_it_to_the_front() {
        let mut files = vec![PathBuf::from("a.json"), PathBuf::from("b.json")];
        remember(&mut files, PathBuf::from("b.json"));
        assert_eq!(
            files,
            vec![PathBuf::from("b.json"), PathBuf::from("a.json")]
        );
    }

    #[test]
    fn only_keeps_the_five_latest_files() {
        let mut files = Vec::new();
        for i in 0..8 {
            remember(&mut files, PathBuf::from(format!("{i}.json")));
        }
        assert_eq!(files.len(), MAX_RECENT);
        assert_eq!(files[0], PathBuf::from("7.json"));
        assert_eq!(files[4], PathBuf::from("3.json"));
    }

    #[test]
    fn recent_files_can_be_saved_and_cleared() {
        let dir = env::temp_dir().join(format!("spud-recents-test-{}", std::process::id()));
        let path = dir.join("recent.json");
        let files = vec![
            PathBuf::from("example with spaces.json"),
            PathBuf::from("users.jsonl"),
        ];
        write_files(&path, &files).unwrap();
        let loaded: Vec<PathBuf> = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded, files);
        write_files(&path, &[]).unwrap();
        assert_eq!(fs::read(&path).unwrap().as_slice(), b"[]");
        fs::remove_dir_all(dir).unwrap();
    }
}
