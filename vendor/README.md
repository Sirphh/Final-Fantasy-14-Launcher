# Vendored patch

`xattr/` is the source of [`xattr` 0.2.3](https://crates.io/crates/xattr/0.2.3), a transitive dependency of `gpui_http_client` through `zed-async-tar`. The only source change is in `src/sys/mod.rs`: on Linux use `libc::ENODATA` instead of the obsolete `libc::ENOATTR` alias. Other platforms keep the upstream behavior. Remove the Cargo patch once an updated GPUI dependency no longer needs it. Upstream MIT and Apache-2.0 licenses are included.
