//! 判断拖进来的东西该切割还是拼装。只看文件名和大小，不做耗时检查。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::manifest::{self, Manifest};
use crate::{Result, SliceError};

#[derive(Debug, Clone)]
pub enum Job {
    Split { src: PathBuf, size: u64 },
    Merge(PartSet),
}

#[derive(Debug, Clone)]
pub struct PartSet {
    pub dir: PathBuf,
    pub base: String,
    /// 按编号数值从小到大排列。
    pub parts: Vec<(u32, PathBuf)>,
    pub manifest: Option<Manifest>,
    pub total: u64,
}

impl Job {
    pub fn display_name(&self) -> String {
        match self {
            Job::Split { src, .. } => file_name(src),
            Job::Merge(set) => set.output_name().to_string(),
        }
    }
}

impl PartSet {
    /// 拼好之后的文件名。
    pub fn output_name(&self) -> &str {
        self.manifest
            .as_ref()
            .map_or(self.base.as_str(), |m| m.original_name.as_str())
    }

    pub fn part_count(&self) -> u32 {
        self.manifest
            .as_ref()
            .map_or(self.parts.len() as u32, |m| m.part_count)
    }
}

#[derive(Debug, Default)]
pub struct Detection {
    pub jobs: Vec<Job>,
    /// 需要用提示条告诉用户的话。
    pub notice: Option<&'static str>,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `video.mp4.001` → `("video.mp4", 1)`。编号是 3 位以上纯数字。
pub fn split_part_name(name: &str) -> Option<(&str, u32)> {
    let (base, idx) = name.rsplit_once('.')?;
    if base.is_empty() || idx.len() < 3 || !idx.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((base, idx.parse().ok()?))
}

/// 目录里的分片组和清单。
struct Listing {
    groups: BTreeMap<String, Vec<(u32, PathBuf)>>,
    manifests: Vec<PathBuf>,
}

fn list(dir: &Path) -> Result<Listing> {
    let mut listing = Listing {
        groups: BTreeMap::new(),
        manifests: Vec::new(),
    };
    for entry in fs::read_dir(dir).map_err(|e| SliceError::io(dir, e))? {
        let entry = entry.map_err(|e| SliceError::io(dir, e))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        // macOS 在移动硬盘上生成的 "._xxx" 附属文件不算分片。
        if name.starts_with("._") {
            continue;
        }
        if name.len() > manifest::SUFFIX.len() && name.ends_with(manifest::SUFFIX) {
            listing.manifests.push(path);
        } else if let Some((base, idx)) = split_part_name(&name) {
            listing
                .groups
                .entry(base.to_string())
                .or_default()
                .push((idx, path));
        }
    }
    listing.manifests.sort();
    for parts in listing.groups.values_mut() {
        parts.sort();
    }
    Ok(listing)
}

fn make_set(
    dir: &Path,
    base: String,
    mut parts: Vec<(u32, PathBuf)>,
    manifest: Option<Manifest>,
) -> Result<PartSet> {
    if let Some(m) = &manifest {
        // 以清单里的文件名为准补齐（清单里的分片名可能和清单名不同）。
        for p in &m.parts {
            let path = dir.join(&p.file);
            if !parts.iter().any(|(_, existing)| *existing == path) && path.is_file() {
                parts.push((p.index, path));
            }
        }
        parts.sort();
    }
    let mut total = 0;
    for (_, path) in &parts {
        total += fs::metadata(path)
            .map_err(|e| SliceError::io(path, e))?
            .len();
    }
    if let Some(m) = &manifest {
        total = m.original_size;
    }
    Ok(PartSet {
        dir: dir.to_path_buf(),
        base,
        parts,
        manifest,
        total,
    })
}

fn set_from_manifest(dir: &Path, manifest_path: &Path, listing: &mut Listing) -> Result<PartSet> {
    let name = file_name(manifest_path);
    let base = name
        .strip_suffix(manifest::SUFFIX)
        .unwrap_or(&name)
        .to_string();
    let m = manifest::read(manifest_path)?;
    let parts = listing.groups.remove(&base).unwrap_or_default();
    make_set(dir, base, parts, Some(m))
}

fn detect_one(path: &Path, notice: &mut Option<&'static str>) -> Result<Job> {
    let meta = fs::metadata(path).map_err(|e| SliceError::io(path, e))?;
    if meta.is_dir() {
        let mut listing = list(path)?;
        if let Some(first) = listing.manifests.first().cloned() {
            if listing.manifests.len() > 1 {
                *notice = Some("文件夹里有多组分片，请拖入其中一个分片");
            }
            return set_from_manifest(path, &first, &mut listing).map(Job::Merge);
        }
        return match listing.groups.len() {
            0 => Err(SliceError::DirNotSplittable),
            1 => {
                let (base, parts) = listing
                    .groups
                    .pop_first()
                    .ok_or(SliceError::DirNotSplittable)?;
                make_set(path, base, parts, None).map(Job::Merge)
            }
            _ => Err(SliceError::MultipleSets),
        };
    }

    let dir = path.parent().unwrap_or(Path::new("."));
    let name = file_name(path);
    if name.len() > manifest::SUFFIX.len() && name.ends_with(manifest::SUFFIX) {
        let mut listing = list(dir)?;
        return set_from_manifest(dir, path, &mut listing).map(Job::Merge);
    }
    if let Some((base, _)) = split_part_name(&name) {
        let mut listing = list(dir)?;
        let mut parts = listing.groups.remove(base).unwrap_or_default();
        if parts.is_empty() {
            parts.push((
                split_part_name(&name).map_or(1, |p| p.1),
                path.to_path_buf(),
            ));
        }
        let manifest_path = dir.join(format!("{base}{}", manifest::SUFFIX));
        let m = if manifest_path.is_file() {
            Some(manifest::read(&manifest_path)?)
        } else {
            None
        };
        return make_set(dir, base.to_string(), parts, m).map(Job::Merge);
    }
    Ok(Job::Split {
        src: path.to_path_buf(),
        size: meta.len(),
    })
}

/// 识别一批输入。同一组分片只算一个任务。
pub fn detect(paths: &[PathBuf]) -> Result<Detection> {
    let mut out = Detection::default();
    for path in paths {
        let path = std::path::absolute(path).map_err(|e| SliceError::io(path, e))?;
        let job = detect_one(&path, &mut out.notice)?;
        let duplicate = out.jobs.iter().any(|other| match (other, &job) {
            (Job::Split { src: a, .. }, Job::Split { src: b, .. }) => a == b,
            (Job::Merge(a), Job::Merge(b)) => a.dir == b.dir && a.base == b.base,
            _ => false,
        });
        if !duplicate {
            out.jobs.push(job);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(dir: &Path, name: &str, body: &[u8]) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, body).unwrap();
        p
    }

    fn one(path: &Path) -> Job {
        let mut d = detect(&[path.to_path_buf()]).unwrap();
        assert_eq!(d.jobs.len(), 1);
        d.jobs.remove(0)
    }

    #[test]
    fn ordinary_and_two_digit_files_are_split() {
        let t = tempfile::tempdir().unwrap();
        for name in ["a.mp4", "a.12", "noext", "001"] {
            let p = touch(t.path(), name, b"xyz");
            assert!(matches!(one(&p), Job::Split { size: 3, .. }), "{name}");
        }
    }

    #[test]
    fn numbered_part_collects_group_sorted_by_value() {
        let t = tempfile::tempdir().unwrap();
        touch(t.path(), "v.mp4.1000", b"c");
        touch(t.path(), "v.mp4.002", b"bb");
        let first = touch(t.path(), "v.mp4.001", b"a");
        touch(t.path(), "other.001", b"zzz");
        let Job::Merge(set) = one(&first) else {
            panic!("应当识别为拼装")
        };
        assert_eq!(set.base, "v.mp4");
        assert_eq!(
            set.parts.iter().map(|p| p.0).collect::<Vec<_>>(),
            vec![1, 2, 1000]
        );
        assert_eq!(set.total, 4);

        // 同一组拖进来多个分片，只算一个任务。
        let d = detect(&[first, t.path().join("v.mp4.002")]).unwrap();
        assert_eq!(d.jobs.len(), 1);
    }

    #[test]
    fn folders() {
        let t = tempfile::tempdir().unwrap();
        let empty = t.path().join("empty");
        fs::create_dir(&empty).unwrap();
        assert!(matches!(
            detect(std::slice::from_ref(&empty)),
            Err(SliceError::DirNotSplittable)
        ));

        touch(&empty, "a.001", b"a");
        assert!(matches!(one(&empty), Job::Merge(_)));
        touch(&empty, "b.001", b"b");
        assert!(matches!(
            detect(std::slice::from_ref(&empty)),
            Err(SliceError::MultipleSets)
        ));

        touch(
            &empty,
            "a.manifest.json",
            br#"{"format_version":1,"original_name":"a","original_size":1,"chunk_size":1024,
                "part_count":1,"parts":[{"index":1,"file":"a.001","size":1,"sha256":"x"}]}"#,
        );
        let Job::Merge(set) = one(&empty) else {
            panic!("应当识别为拼装")
        };
        assert!(set.manifest.is_some());
        assert!(matches!(one(&empty.join("a.manifest.json")), Job::Merge(_)));
    }

    #[test]
    fn hostile_or_newer_manifest_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let bad = touch(
            t.path(),
            "a.manifest.json",
            br#"{"format_version":1,"original_name":"../evil","original_size":1,"chunk_size":1024,
                "part_count":1,"parts":[{"index":1,"file":"a.001","size":1,"sha256":"x"}]}"#,
        );
        assert!(matches!(
            detect(std::slice::from_ref(&bad)),
            Err(SliceError::ManifestInvalid { .. })
        ));
        fs::write(&bad, br#"{"format_version":2}"#).unwrap();
        assert!(matches!(detect(&[bad]), Err(SliceError::ManifestTooNew)));
    }

    #[test]
    fn missing_path_is_an_io_error() {
        assert!(matches!(
            detect(&[PathBuf::from("/no/such/file")]),
            Err(SliceError::Io { .. })
        ));
    }
}
