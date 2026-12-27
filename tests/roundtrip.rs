use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use slice_core::detect::{Job, PartSet, detect};
use slice_core::merge::{MergeOptions, Verified, merge};
use slice_core::split::{SplitOptions, SplitSummary, split};
use slice_core::{ProgressTick, SliceError};

const CHUNK: u64 = 4096;
const SPLIT: SplitOptions = SplitOptions {
    full_file_hash: true,
};
const MERGE: MergeOptions = MergeOptions { verify: true };

/// 可复现的伪随机内容。
fn random_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

fn source(dir: &Path, len: usize) -> (PathBuf, Vec<u8>) {
    let data = random_bytes(len, len as u64 + 1);
    let path = dir.join("video.mp4");
    fs::write(&path, &data).unwrap();
    (path, data)
}

fn do_split(src: &Path, out: &Path, chunk: u64) -> slice_core::Result<SplitSummary> {
    split(src, out, chunk, SPLIT, &AtomicBool::new(false), &mut |_| {})
}

fn part_set(path: &Path) -> PartSet {
    match detect(&[path.to_path_buf()]).unwrap().jobs.remove(0) {
        Job::Merge(set) => set,
        Job::Split { .. } => panic!("应当识别为拼装"),
    }
}

fn do_merge(set: &PartSet, out: &Path) -> slice_core::Result<slice_core::merge::MergeSummary> {
    merge(set, out, MERGE, &AtomicBool::new(false), &mut |_| {})
}

#[test]
fn round_trips_at_every_boundary() {
    for len in [CHUNK - 1, CHUNK, CHUNK + 1, 10 * CHUNK, 10 * CHUNK + 7] {
        let t = tempfile::tempdir().unwrap();
        let (src, data) = source(t.path(), len as usize);
        let out = t.path().join("Split").join("x");
        if len <= CHUNK {
            assert!(matches!(
                do_split(&src, &out, CHUNK),
                Err(SliceError::NoNeedToSplit { limit: CHUNK })
            ));
            assert!(!t.path().join("Split").exists(), "不应创建任何目录");
            continue;
        }
        let summary = do_split(&src, &out, CHUNK).unwrap();
        assert_eq!(u64::from(summary.part_count), len.div_ceil(CHUNK));
        let set = part_set(&summary.first_part);
        let m = set.manifest.as_ref().unwrap();
        for part in &m.parts {
            let want = CHUNK.min(len - u64::from(part.index - 1) * CHUNK);
            assert_eq!(part.size, want);
            assert_eq!(fs::metadata(out.join(&part.file)).unwrap().len(), want);
        }
        let merged = do_merge(&set, &t.path().join("Merged")).unwrap();
        assert_eq!(merged.verified, Verified::Verified);
        assert_eq!(merged.file.file_name().unwrap(), "video.mp4");
        assert_eq!(fs::read(&merged.file).unwrap(), data);

        // 清单里的整文件哈希和原文件一致。
        use sha2::{Digest, Sha256};
        assert_eq!(summary.sha256.unwrap(), hex::encode(Sha256::digest(&data)));

        // 直接按顺序拼接也能得到原文件（7-Zip / cat / copy /b 的做法）。
        let mut joined = Vec::new();
        for part in &m.parts {
            joined.extend(fs::read(out.join(&part.file)).unwrap());
        }
        assert_eq!(joined, data);
    }
}

#[test]
fn large_blocks_hash_correctly() {
    let t = tempfile::tempdir().unwrap();
    let (src, data) = source(t.path(), 3 * 1024 * 1024 + 5);
    let summary = do_split(&src, &t.path().join("out"), 1024 * 1024).unwrap();
    use sha2::{Digest, Sha256};
    assert_eq!(summary.sha256.unwrap(), hex::encode(Sha256::digest(&data)));
    let merged = do_merge(&part_set(&summary.first_part), &t.path().join("m")).unwrap();
    assert_eq!(fs::read(merged.file).unwrap(), data);
}

fn prepared(len: u64) -> (tempfile::TempDir, PathBuf, Vec<u8>) {
    let t = tempfile::tempdir().unwrap();
    let (src, data) = source(t.path(), len as usize);
    let out = t.path().join("parts");
    do_split(&src, &out, CHUNK).unwrap();
    (t, out, data)
}

#[test]
fn missing_part_is_reported() {
    for (gone, index) in [
        ("video.mp4.001", 1),
        ("video.mp4.003", 3),
        ("video.mp4.005", 5),
    ] {
        let (t, out, _) = prepared(5 * CHUNK);
        fs::remove_file(out.join(gone)).unwrap();
        let set = part_set(&out);
        match do_merge(&set, &t.path().join("m")) {
            Err(SliceError::MissingPart {
                index: i,
                expected_name,
            }) => {
                assert_eq!(i, index);
                assert_eq!(expected_name, gone);
            }
            other => panic!("{other:?}"),
        }
        assert!(!t.path().join("m").exists());
    }
}

#[test]
fn truncated_part_is_reported() {
    let (t, out, _) = prepared(3 * CHUNK);
    fs::write(out.join("video.mp4.002"), b"short").unwrap();
    assert!(matches!(
        do_merge(&part_set(&out), &t.path().join("m")),
        Err(SliceError::PartSizeMismatch { index: 2 })
    ));
}

#[test]
fn corrupted_part_leaves_nothing_behind() {
    let (t, out, _) = prepared(4 * CHUNK + 9);
    let victim = out.join("video.mp4.003");
    let mut bytes = fs::read(&victim).unwrap();
    bytes[17] ^= 0x01;
    fs::write(&victim, bytes).unwrap();
    let merged = t.path().join("m");
    assert!(matches!(
        do_merge(&part_set(&out), &merged),
        Err(SliceError::PartCorrupted { index: 3, .. })
    ));
    assert!(!merged.exists());

    // 关掉校验就照样拼，并如实标记。
    let s = merge(
        &part_set(&out),
        &merged,
        MergeOptions { verify: false },
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(s.verified, Verified::Disabled);
}

#[test]
fn works_without_a_manifest() {
    let (t, out, data) = prepared(3 * CHUNK + 1);
    fs::remove_file(out.join("video.mp4.manifest.json")).unwrap();
    let merged = do_merge(&part_set(&out.join("video.mp4.002")), &t.path().join("m")).unwrap();
    assert_eq!(merged.verified, Verified::NoManifest);
    assert_eq!(fs::read(merged.file).unwrap(), data);

    fs::remove_file(out.join("video.mp4.002")).unwrap();
    assert!(matches!(
        do_merge(&part_set(&out.join("video.mp4.001")), &t.path().join("m2")),
        Err(SliceError::MissingPart { index: 2, .. })
    ));
}

#[test]
fn zero_based_parts_are_accepted() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("a.000"), b"he").unwrap();
    fs::write(t.path().join("a.001"), b"llo").unwrap();
    let merged = do_merge(&part_set(&t.path().join("a.000")), &t.path().join("m")).unwrap();
    assert_eq!(fs::read(merged.file).unwrap(), b"hello");
}

fn cancel_on_first_tick(run: impl FnOnce(&AtomicBool, &mut dyn FnMut(ProgressTick))) {
    let cancel = AtomicBool::new(false);
    run(&cancel, &mut |_| cancel.store(true, Ordering::Relaxed));
}

#[test]
fn cancelling_split_removes_output() {
    let t = tempfile::tempdir().unwrap();
    let (src, _) = source(t.path(), 10 * CHUNK as usize);
    let out = t.path().join("out");
    cancel_on_first_tick(|cancel, tick| {
        assert!(matches!(
            split(&src, &out, CHUNK, SPLIT, cancel, tick),
            Err(SliceError::Cancelled)
        ));
    });
    assert!(!out.exists());
    assert!(src.exists());
}

#[test]
fn cancelling_merge_removes_temp_file() {
    let (t, parts, _) = prepared(10 * CHUNK);
    let out = t.path().join("m");
    let set = part_set(&parts);
    cancel_on_first_tick(|cancel, tick| {
        assert!(matches!(
            merge(&set, &out, MERGE, cancel, tick),
            Err(SliceError::Cancelled)
        ));
    });
    assert!(!out.exists());
}

#[test]
fn existing_folder_is_never_deleted() {
    let t = tempfile::tempdir().unwrap();
    let (src, _) = source(t.path(), 3 * CHUNK as usize);
    let out = t.path().join("out");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("keep.txt"), b"mine").unwrap();
    assert!(do_split(&src, &out, CHUNK).is_err());
    assert!(out.join("keep.txt").exists());
}

#[test]
fn four_digit_numbering() {
    let t = tempfile::tempdir().unwrap();
    let (src, data) = source(t.path(), 1500);
    let out = t.path().join("out");
    let summary = do_split(&src, &out, 1).unwrap();
    assert_eq!(summary.part_count, 1500);
    assert!(out.join("video.mp4.0001").exists());
    assert!(out.join("video.mp4.1500").exists());
    assert!(!out.join("video.mp4.001").exists());
    let merged = do_merge(&part_set(&out), &t.path().join("m")).unwrap();
    assert_eq!(fs::read(merged.file).unwrap(), data);
}
