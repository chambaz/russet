# Field manual

Run `APP_URL=http://127.0.0.1:8080 cargo run --locked -- russet:build` in this directory. Serve the result with `python3 -m http.server 8080 -d _site`.

Try searching for “deployment” and follow the result to the nested build reference. The chapter list works without JavaScript. The search script reads the generated JSON once and filters in the browser. The document template uses the Markdown heading IDs and selects a code theme using the reader's color preference.
