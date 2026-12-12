---
title: Building for production
---
## Generate files

Choose a deployment URL before running the build.

```sh
APP_URL=https://example.org/manual cargo run -- russet:build
```

Upload the contents of `_site` to the configured path.
