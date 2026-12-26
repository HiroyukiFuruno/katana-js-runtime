/* Copyright 2018-2019 the Deno authors. All rights reserved. MIT license. */
pub(super) fn krr_release_archive_sha256(target: &str) -> Option<&'static str> {
  match target {
    "aarch64-apple-darwin" => {
      Some("a4a5484444ad4b5f10dc7bed141236dd9dbeabf2006d14520f19b935d4db4227")
    }
    "x86_64-unknown-linux-gnu" => {
      Some("b6683e9afcb77fbd8cb2c3acf45d34d52029ab216b332522c95179c12f0fed3c")
    }
    "x86_64-pc-windows-msvc" => {
      Some("0b17ca072bae37dd4ff00e6014d2b413becb031c9342ee11cb8226a5881f62b2")
    }
    _ => None,
  }
}

pub(super) fn krr_release_binding_sha256(target: &str) -> Option<&'static str> {
  match target {
    "aarch64-apple-darwin" => {
      Some("b9d5652ebca515eb2bf4c2ee4a6551b2567117b5aa720f430d2032616dd7e3b5")
    }
    "x86_64-unknown-linux-gnu" => {
      Some("3e4d5fecdbe0f98a6017e69d7ca82519a77fb032c5eb5e4cdbecdd3e2ec519d5")
    }
    "x86_64-pc-windows-msvc" => {
      Some("4fbdc0fbb831ff7b26962f0273d77a66fbc3bbb596fbe9e9022c0128f8c88099")
    }
    _ => None,
  }
}
