/* Copyright 2018-2019 the Deno authors. All rights reserved. MIT license. */
use std::env;
use std::fs;
use super::archive_urls::{
  BindingSource, DEFAULT_ARTIFACT_BASE, UrlVars, archive_urls,
  candidate_urls, expand_url_template, replace_non_alphanumeric,
  resolve_binding_source, resolved_tag,
};

const TEST_VARS: UrlVars = UrlVars {
  tag: "v139.0.0",
  version: "140.0.0",
  target: "x86_64-unknown-linux-gnu",
  profile: "release",
  features: "_ptrcomp",
  file: "librusty_v8_ptrcomp_release_x86_64-unknown-linux-gnu.a.gz",
};

#[test]
fn test_resolved_tag() {
  assert_eq!(resolved_tag(None, "140.0.0"), "v140.0.0");
  /* Overrides are used verbatim: no `v` is prepended. */
  assert_eq!(resolved_tag(Some("nightly"), "140.0.0"), "nightly");
  assert_eq!(resolved_tag(Some("v139.0.0"), "140.0.0"), "v139.0.0");
}

#[test]
fn test_expand_url_template() {
  assert_eq!(
    expand_url_template(
      "https://ex.com/{tag}/{version}/{target}/{profile}{features}/{file}",
      &TEST_VARS
    ),
    "https://ex.com/v139.0.0/140.0.0/x86_64-unknown-linux-gnu/\
     release_ptrcomp/librusty_v8_ptrcomp_release_x86_64-unknown-linux-gnu.a.gz"
  );
}

#[test]
fn test_candidate_urls_no_mirror() {
  assert_eq!(
    candidate_urls(None, false, &TEST_VARS),
    vec![format!(
      "{DEFAULT_ARTIFACT_BASE}/v139.0.0/{}",
      TEST_VARS.file
    )]
  );
}

#[test]
fn test_candidate_urls_http_mirror() {
  /* A remote base mirror keeps the `{base}/{tag}/{file}` layout and fails */
  /* closed: no flat layout for remote mirrors, no upstream fallback. */
  assert_eq!(
    candidate_urls(Some("https://mirror.example"), false, &TEST_VARS),
    vec![format!(
      "https://mirror.example/v139.0.0/{}",
      TEST_VARS.file
    )]
  );
}

#[test]
fn test_candidate_urls_filesystem_mirror() {
  /* Filesystem mirrors additionally try the flat `{base}/{file}` layout. */
  assert_eq!(
    candidate_urls(Some("/opt/cache"), false, &TEST_VARS),
    vec![
      format!("/opt/cache/v139.0.0/{}", TEST_VARS.file),
      format!("/opt/cache/{}", TEST_VARS.file),
    ]
  );
}

#[test]
fn test_candidate_urls_template_mirror() {
  /* A template mirror is used verbatim after substitution; no tag/flat */
  /* variants are derived from it. */
  assert_eq!(
    candidate_urls(
      Some("https://mirror.example/artifacts/{version}/{file}"),
      false,
      &TEST_VARS
    ),
    vec![format!(
      "https://mirror.example/artifacts/140.0.0/{}",
      TEST_VARS.file
    )]
  );
}

#[test]
fn test_archive_urls_file() {
  /* A non-directory value is used verbatim, whether it exists or not. */
  assert_eq!(
    archive_urls("/path/to/custom_archive.a.gz", "lib.a.gz", "lib.a"),
    vec!["/path/to/custom_archive.a.gz".to_string()]
  );
  assert_eq!(
    archive_urls("https://ex.com/lib.a.gz", "lib.a.gz", "lib.a"),
    vec!["https://ex.com/lib.a.gz".to_string()]
  );
}

#[test]
fn test_archive_urls_directory() {
  /* A directory is searched for the expected artifact filename, gzipped */
  /* first, then plain. */
  let dir = env::temp_dir()
    .join(format!("rusty_v8_archive_dir_{}", std::process::id()));
  fs::create_dir_all(&dir).unwrap();
  assert_eq!(
    archive_urls(dir.to_str().unwrap(), "lib.a.gz", "lib.a"),
    vec![
      dir.join("lib.a.gz").to_string_lossy().into_owned(),
      dir.join("lib.a").to_string_lossy().into_owned(),
    ]
  );
  fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_resolve_binding_source_precedence() {
  /* RUSTY_V8_SRC_BINDING_PATH wins over RUSTY_V8_SRC_BINDING_URL. */
  assert_eq!(
    resolve_binding_source(
      Some("/gen/binding.rs".into()),
      Some("https://ex.com/binding.rs".into())
    ),
    BindingSource::Path("/gen/binding.rs".into())
  );
  assert_eq!(
    resolve_binding_source(None, Some("https://ex.com/binding.rs".into())),
    BindingSource::Url("https://ex.com/binding.rs".into())
  );
  assert_eq!(
    resolve_binding_source(None, None),
    BindingSource::Candidates
  );
  /* A set-but-empty URL counts as unset. */
  assert_eq!(
    resolve_binding_source(None, Some(String::new())),
    BindingSource::Candidates
  );
}

#[test]
fn test_cache_key_derivation() {
  /* The cargo-home cache file name is the escaped `<tag>/<file>` key, so */
  /* it does not depend on which mirror served the bytes. */
  assert_eq!(
    replace_non_alphanumeric(
      "v139.0.0/librusty_v8_release_aarch64-apple-darwin.a.gz"
    ),
    "v139_0_0_librusty_v8_release_aarch64_apple_darwin_a_gz"
  );
}

#[test]
fn test_candidate_urls_mirror_fallback() {
  /* RUSTY_V8_MIRROR_FALLBACK=1 appends the upstream release after the */
  /* mirror entries. */
  assert_eq!(
    candidate_urls(Some("/opt/cache"), true, &TEST_VARS),
    vec![
      format!("/opt/cache/v139.0.0/{}", TEST_VARS.file),
      format!("/opt/cache/{}", TEST_VARS.file),
      format!("{DEFAULT_ARTIFACT_BASE}/v139.0.0/{}", TEST_VARS.file),
    ]
  );
  /* Without a mirror the flag changes nothing: upstream is the only */
  /* candidate either way. */
  assert_eq!(
    candidate_urls(None, true, &TEST_VARS),
    candidate_urls(None, false, &TEST_VARS)
  );
}
