/* Copyright 2018-2019 the Deno authors. All rights reserved. MIT license. */
use std::env;
use std::fs;
use std::path::Path;

use super::checksum::{
  ArtifactChecksum, read_checksum, verify_pinned_source,
  verify_recorded_artifact, write_checksum,
};
use super::prebuilt_artifact::static_checksum_path;
use super::sha256::{Sha256, sha256_hex};
use super::BuildResult;

#[test]
fn test_sha256_vectors() {
  /* FIPS 180-4 test vectors. */
  assert_eq!(
    sha256_hex(b""),
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
  );
  assert_eq!(
    sha256_hex(b"abc"),
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
  );
  assert_eq!(
    sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
    "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
  );
  assert_eq!(
    sha256_hex(&[b'a'; 1_000_000]),
    "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
  );
}

#[test]
fn test_sha256_streaming_updates() {
  /* Odd-sized updates must produce the same digest as a single one: this */
  /* exercises the partial-block carry logic across block boundaries. */
  let data = [b'a'; 1_000_000];
  for chunk_size in [1, 37, 63, 64, 65, 999] {
    let mut hasher = Sha256::new();
    for chunk in data.chunks(chunk_size) {
      hasher.update(chunk);
    }
    assert_eq!(
      hasher.finish_hex(),
      "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
      "chunk size {chunk_size}"
    );
  }
}

#[test]
fn test_verify_pinned_source() {
  let path = env::temp_dir()
    .join(format!("rusty_v8_pinned_source_{}", std::process::id()));
  fs::write(&path, b"abc").unwrap();
  let good =
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
  /* No pin: everything passes. Matching pin (any case): passes. */
  assert!(verify_pinned_source(&path, None).is_ok());
  assert!(verify_pinned_source(&path, Some(good)).is_ok());
  assert!(
    verify_pinned_source(&path, Some(good.to_uppercase().as_str())).is_ok()
  );
  /* Wrong pin: fails. */
  assert!(verify_pinned_source(&path, Some(&"0".repeat(64))).is_err());
  fs::remove_file(&path).unwrap();
}

#[test]
fn test_checksum_read_write() -> BuildResult<()> {
  let path = env::temp_dir()
    .join(format!("rusty_v8_checksum_{}.sum", std::process::id()));

  /* Legacy format: the bare source URL, as written by older builds. */
  fs::write(&path, "https://ex.com/lib.a.gz")?;
  let legacy = read_checksum(&path).ok_or("legacy checksum is missing")?;
  assert_eq!(legacy.url, "https://ex.com/lib.a.gz");
  assert_eq!(legacy.archive_sha256, None);
  assert_eq!(legacy.sha256, None);

  /* Current format round-trips. */
  write_checksum(
    &path,
    &ArtifactChecksum {
      url: "https://ex.com/lib.a.gz".to_string(),
      archive_sha256: Some("aa".repeat(32)),
      sha256: Some("bb".repeat(32)),
    },
  )?;
  let current = read_checksum(&path).ok_or("written checksum is missing")?;
  assert_eq!(current.url, "https://ex.com/lib.a.gz");
  assert_eq!(current.archive_sha256, Some("aa".repeat(32)));
  assert_eq!(current.sha256, Some("bb".repeat(32)));

  fs::remove_file(&path)?;
  Ok(())
}

#[test]
fn test_verify_recorded_artifact() {
  let path =
    env::temp_dir().join(format!("rusty_v8_recorded_{}", std::process::id()));
  fs::write(&path, b"abc").unwrap();
  let abc_hash =
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
  assert_recorded_artifact_reuse_cases(&path, abc_hash);

  fs::remove_file(&path).unwrap();
  let _ = fs::remove_file(static_checksum_path(&path));
}

fn assert_recorded_artifact_reuse_cases(path: &Path, abc_hash: &str) {
  let record = |sha256: Option<String>| ArtifactChecksum {
    url: "https://ex.com/lib.a.gz".to_string(),
    archive_sha256: None,
    sha256,
  };
  assert!(verify_recorded_artifact(
    path,
    &record(Some(abc_hash.to_string())),
    None
  ));
  assert!(!verify_recorded_artifact(
    path,
    &record(Some("00".repeat(32))),
    None
  ));

  /* A legacy record without a hash forces a re-fetch: the on-disk bytes */
  /* are not adopted as truth, so pre-existing corruption cannot be */
  /* grandfathered in. */
  assert!(!verify_recorded_artifact(path, &record(None), None));

  /* A pinned archive hash cannot be checked against a record without one. */
  assert!(!verify_recorded_artifact(
    path,
    &record(Some(abc_hash.to_string())),
    Some(&"0".repeat(64))
  ));
}
