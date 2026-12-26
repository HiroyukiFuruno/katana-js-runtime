/* Copyright 2018-2019 the Deno authors. All rights reserved. MIT license. */
use fslock::LockFile;
use std::env;

#[path = "build-support/archive_urls.rs"]
mod archive_urls;
#[path = "build-support/artifact_download.rs"]
mod artifact_download;
#[path = "build-support/checksum.rs"]
mod checksum;
#[path = "build-support/download.rs"]
mod download;
#[path = "build-support/install_archive.rs"]
mod install_archive;
#[path = "build-support/link.rs"]
mod link;
#[path = "build-support/link_flags.rs"]
mod link_flags;
#[path = "build-support/prebuilt_artifact.rs"]
mod prebuilt_artifact;
#[path = "build-support/sha256.rs"]
mod sha256;
use link::print_prebuilt_src_binding_path;
use link_flags::print_link_flags;
use prebuilt_artifact::download_static_lib_binaries;

type BuildResult<T> = Result<T, Box<dyn std::error::Error>>;

const RERUN_ENVIRONMENT_KEYS: &[&str] = &[
  "CXXSTDLIB",
  "DENO_TRYBUILD",
  "DOCS_RS",
  "GN_ARGS",
  "OUT_DIR",
  "PYTHON",
  "RUSTY_V8_ARCHIVE",
  "RUSTY_V8_ARCHIVE_SHA256",
  "RUSTY_V8_MIRROR",
  "RUSTY_V8_MIRROR_TAG",
  "RUSTY_V8_MIRROR_FALLBACK",
  "RUSTY_V8_SKIP_DOWNLOAD",
  "RUSTY_V8_SRC_BINDING_PATH",
  "RUSTY_V8_SRC_BINDING_URL",
  "V8_FORCE_DEBUG",
  "V8_FROM_SOURCE",
];

pub(super) fn configure() -> BuildResult<()> {
  emit_rerun_directives();
  if env::var_os("DOCS_RS").is_some() {
    return print_prebuilt_src_binding_path();
  }
  print_link_flags()?;
  if env::var_os("DENO_TRYBUILD").is_some() {
    let binding = env::var("RUSTY_V8_SRC_BINDING_PATH")
      .map_err(|error| format!("RUSTY_V8_SRC_BINDING_PATH: {error}"))?;
    println!("cargo:rustc-env=RUSTY_V8_SRC_BINDING_PATH={binding}");
    return Ok(());
  }
  reject_source_build_request()?;
  configure_runtime()
}

fn reject_source_build_request() -> BuildResult<()> {
  if env_bool("V8_FROM_SOURCE") {
    return Err(
      "V8_FROM_SOURCE=1 is unsupported by katana-render-runtime: the package \
        does not include the V8 GN source tree and build tools. Remove this \
        variable to use the normal pinned prebuilt-artifact path."
        .into(),
    );
  }
  Ok(())
}

fn emit_rerun_directives() {
  println!("cargo:rerun-if-changed=vendor/private-v8/PROVENANCE.json");

  /* These are all the environment variables that we check. This is */
  /* probably more than what is needed, but missing an important */
  /* variable can lead to broken links when switching rusty_v8 */
  /* versions. */
  for key in rerun_environment_keys() {
    println!("cargo:rerun-if-env-changed={key}");
  }
}

fn rerun_environment_keys() -> &'static [&'static str] {
  RERUN_ENVIRONMENT_KEYS
}

fn configure_runtime() -> BuildResult<()> {
  /* Cargo likes to run multiple build scripts at once sometimes. */
  /* Nothing that follows is safe to run multiple times at once, */
  /* because we store everything in a parent directory of OUT_DIR. */
  let _lockfile = acquire_lock()?;
  print_prebuilt_src_binding_path()?;
  download_static_lib_binaries()
}

fn acquire_lock() -> BuildResult<LockFile> {
  let root = env::current_dir()?;
  let out_dir = env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?;
  let absolute = root.join(out_dir);
  let parent = absolute
    .ancestors()
    .nth(2)
    .ok_or_else(|| format!("OUT_DIR has no build directory: {}", absolute.display()))?;
  let path = parent.join("v8.fslock");
  let mut lockfile = LockFile::open(&path)
    .map_err(|error| format!("could not open V8 lock {}: {error}", path.display()))?;
  lockfile
    .lock_with_pid()
    .map_err(|error| format!("could not acquire V8 lock {}: {error}", path.display()))?;
  println!("lockfile: {path:?}");
  Ok(lockfile)
}

fn env_bool(key: &str) -> bool {
  matches!(
    env::var(key).unwrap_or_default().as_str(),
    "true" | "1" | "yes"
  )
}

#[cfg(test)]
#[path = "build-support/archive_urls_tests.rs"]
mod archive_urls_tests;
#[cfg(test)]
#[path = "build-support/artifact_integrity_tests.rs"]
mod artifact_integrity_tests;
#[path = "build-support/release_artifacts.rs"]
mod release_artifacts;
