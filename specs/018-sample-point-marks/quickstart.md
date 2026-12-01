# Quickstart: validating the sample marks

## Automated

```text
cargo test -p la-host sample_marks
cargo test -p la-host settings
cargo test -p la-app
cargo bench -p la-host --bench sample_marks     # compare with the recorded baseline
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
```

Expected: all pass; the bench with the layer hidden is within noise of the plan alone.

## Manual (virtual device, no hardware)

1. Start the application, choose the virtual device, capture a few thousand samples.
2. Open the **View** menu: the entry for sample marks is there, without a tick (default off).
3. Zoom in until neighbouring samples are about 20 px apart. Click the entry: the tick appears and every
   signal shows dots on its flat parts, none on an edge, one on the sample just before each edge.
4. Zoom out step by step: at one step all dots on all signals vanish together; the tick stays. Zoom in one
   step: all return. (SC-002)
5. Untick: the dots go; compare with a screenshot from before the feature: identical. (SC-005)
6. Close and start again with the layer on: the layer is still on. Switch the language to German and Ukrainian:
   the entry is translated and the menu is not clipped.
7. Start a live capture with the layer on and zoomed in: dots follow the data without visible lag.
