# node-assets

`server/entry-http.cjs` and the other files here are staged at build time from
REEV_ORIG_ROOT (the original REEV tree). They are intentionally NOT committed
to this repo. The backend HTTP entry point is `server/entry-http.cjs`
(~15.9 MB minified bundle); ask the backend lane for the slice tarball
(reev-backend-slice-*.tgz) if it is missing.
