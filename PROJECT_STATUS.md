# PixelVoid 0.2.47 handover

## 0.2.47 · 30 December 2026

- Use an explicit icon for the Start menu shortcut and include fallback resources for Windows builds without rc.exe on PATH.
- Native Windows UI and installation remain unverified.

## 0.2.46 · 30 December 2026

- Render Quick access, drive and folder icons with separate small, list and grid art to keep outlines continuous on scaled displays.
- Native Windows UI and installation remain unverified.

## 0.2.45 · 30 December 2026

- Show folder and location icons in Browse, including Grid, List and Quick access.
- Keep export naming guidance outside the text input. Merge editor actions into one toolbar and show the source filename beside its dimensions.
- Native Windows UI and installation remain unverified.

## 0.2.44 · 30 December 2026

- Estimate opacity for isolated translucent white marks and preserve underlying texture in stills.
- Native Windows UI and installation remain unverified.

## 0.2.43 · 30 December 2026

- Fill supports selections against the frame boundary. Compare opens with a draggable divider. Failed repairs return to the last available view.
- Add transparent padding to Windows taskbar and title bar icons.
- Native Windows UI and installation remain unverified.

## 0.2.42 · 30 December 2026

- Open still images in Fill mode. Isolate bright marks with a clean dark border to preserve nearby pixels.
- Use a smaller transparent desktop shortcut icon. Window and taskbar artwork are unchanged.
- Native Windows UI and installation remain unverified.

## 0.2.41 · 30 December 2026

- Show Remove watermark after selection and guide the user to Export copy.
- Align overlays and pointer coordinates at fractional display scales. Use the final drag position when releasing.
- Browse continuously with virtual rows and bounded thumbnail storage.
- Use the transparent four-tile app mark, flat controls and matching history arrows.
- Native Windows UI and installation remain unverified.

## 0.2.40 · 30 December 2026

- Removed the background tint from export choices and retained the one-pixel cyan underline.
- Native Windows UI and installation remain unverified.

## 0.2.39 · 30 December 2026

- Matched the FileCrawler reference with a #0A0A0C workspace and #111113 toolbars.
- Settings uses an inset navigation strip and neutral selected rows with cyan indicators.
- Native Windows UI and installation remain unverified.

## 0.2.38 · 30 December 2026

- Pure black workspace, sidebar, header and footer backgrounds across the custom UI.
- Bright cyan labels and thin underlines with translucent cyan selection highlights.
- Native Windows UI and installation remain unverified.

## 0.2.37 · 30 December 2026

- Compact settings, grouped editor controls and new icons with tooltips.
- Export choices use a softer cyan and a single-pixel underline.
- Native Windows UI and installation remain unverified.

## 0.2.36 · 30 December 2026

- Export choices use cyan underlines. Preset indicators follow the current settings.
- Restored solid black and cyan surfaces without glass, gradients or background lighting. Buttons and fields use 5 px corners. Kept plain-language labels.
- Added vector icons with hover labels to the editor, window controls and file browser.
- Added labelled switches for binary settings, noise guard, AI smoothing, learned blend and flicker reduction.
- Native Windows UI and installation remain unverified.

## 0.2.35 · 30 December 2026

- Translucent panels, softer corners and rounded fields across the main app.
- Clearer instructions, semibold headings and named frame controls. Fixed clipped selection outlines on compact windows.
- Cached soft lighting on static screens keeps the video preview free of backdrop filters.
- Native Windows UI and installation remain unverified.

## 0.2.34 · 30 December 2026

- Black and cyan workspace, clearer tool selection and primary actions, compact navigation and a simpler opening screen.
- The UI capture harness uses the app palette. On this Linux renderer the raw buffers are BGRA.
- Native Windows UI and installation remain unverified.

## 0.2.33

Implemented the remaining video work. Tracking verifies wide jumps on the following sample. Learned blend adds affine context flow, interpolation across supported mask cells, and multi-region bidirectional donor selection. Source timing uses a streamed RGB Matroska pipe for CPU H.264, H.265 and lossless RGB. No new external model. The learned stage weights aligned repairs and LaMa completes unresolved pixels.

The original functional scope is implemented. Release activities still require Windows hardware, representative footage and the publisher certificate. Release signing is handled by Sign-Release.ps1. Do not imply that signing has taken place.

### Verification on 30 December 2026

- Linux with FFmpeg 7.1.6 and Rust 1.94. The standard suite passed 101 cases, plus a separate six-frame tracker case with 55 review pixels of movement per sample. All six opt-in checks passed separately, including model repair, CPU backend, LaMa image and video inference, source timing and the CPU benchmark. The complete test.sh regression suite passed.
- Source video export retained timestamps of 0, 40, 160, 200, 400, 600, 800 and 960 ms on an eight-frame synthetic clip. Two protected frames kept their mark. The separate trimmed LaMa case checked six video frames, including the protected interval, and non-silent audio.
- The two-thread CPU benchmark using the 512 model reported 14.54 s setup, 10.81 s first repair, 11.26 s warm repair and 880 MiB process peak. A separate 8 MP mask-only stress run performed eight erase, feather and trim cycles plus undo and redo in 2.03 s. These measurements apply only to this Linux environment.
- Rebuilt both x64 executables from the source archive. Confirmed four embedded Windows dialog templates and compared the 19 portable files against the extracted NSIS payload. No Windows launch, Narrator, physical display scaling, GPU, desktop audio, install/uninstall or real user footage validation was performed. The installer and binaries are unsigned.

## 0.2.32

- Windows F9 uses native dialog resources 301–304 in packaging/icon.rc, src/access.rs and the existing dispatcher. The resource compiler is needed for keyboard dialogs. Other screens remain Iced. Native keyboard focus, Narrator, layout and DPI require Windows validation.
- PV13 uses the PV12 layout. Temporal tag 2 is valid only for AI regions and selects the learned fusion model. The network uses 9 inputs, 12 hidden units and 3 outputs. src/ai/history/train_fusion.py produces the embedded weights from synthetic data. No external video model or new service. History remains bounded and uses raw repairs. An eligible single AI region also uses a one-frame lookahead crop during export.
- Development build. No runtime testing this batch. Native signing requires an owner certificate. Remaining work includes validation of real footage, Windows hardware and accessibility. Existing signing scripts are provided. Do not present experimental blending as an end-to-end video inpainting model.

## 0.2.31

AI smoothing now includes source pixel transfer into a reduced LaMa mask, long-range block matching, conservative motion gap filling and three-frame fusion in src/ai/history. No new weights. A dedicated learned multi-frame model, native accessibility integration and signing remain open. Tests deferred by user until development is complete. The Windows build is untested.

## 0.2.30

The F1 command menu and optional F10 frame live in commands.rs. The native frame remains the default. Check screen reader support, Windows keyboard focus, DPI, snapping, drag and fullscreen transitions on device.

## 0.2.29

The halo module scans the current frame with eight directional probes. Temporal video history uses dense integer patch matching with a reverse check. Validate on textured footage and Windows GPUs. Large displacement, flow completion, multi-frame learned inpainting, accessibility and signing remain open.

## 0.2.28

Shadow sweep and clipping, AI buffer reuse, mask inspector and NSIS installer. Test install, upgrade, removal, display scaling and DirectML on real Windows hardware. No certificate applied.

## 0.2.27

Batch filtering keeps the original queue indices for actions and paginates after filtering. New cancellations use the existing interrupted state. Legacy failures marked cancelled load as interrupted. Windows checks and signing remain pending.

## 0.2.26

Direct and queued exports share an active-time rate estimator. AI workers publish frame completion to the encoder monitor. test.sh checks a paused RGB stream using a synthetic producer. Native Windows checks and signing are still pending.

## 0.2.25

Added test exports and file size projections. Sample jobs clone video options and reuse the normal export pipeline. Check Windows playback and sample quality on target hardware, especially with LaMa.

## 0.2.24

Added quick export choices, session reuse, encoder list caching and trim-aware target video size. Native Windows layout, device and GPU checks remain open.

## 0.2.23

Codec index 3 selects libx264rgb at CRF 0, CPU only, no bitrate. Direct and queued exports use the same video options. Existing codec indices and defaults are unchanged. The standalone test.sh RGB case checks trimmed footage outside a repair box. Native Windows playback and signing remain open. Verify player support before distributing lossless masters.

## Current scope

The 0.1.2 Rust project continues in place. Stage 1 now covers multiple editable regions, raster and polygon masks, move/resize, navigation, history, shortcuts and PNG interchange. Stage 2 includes synchronized comparison wipe, hold-original during comparison, zoom indication and variable review speed. Version 0.1.4 adds independent region settings, stroke grouping, dual views, timestamp stepping, fullscreen, a six-sample timeline strip and optional Windows preview audio. See README for operating details.

Version 0.1.5 adds single-colour Eco analysis, manual RGB adjustment, spatially varying opacity, noise suppression during estimation, confidence visualization and reusable profiles. Use the README for controls and limitations.

Version 0.1.6 adds fixed-size tracking, manual position keys, per-region timing and optional temporal smoothing. See README for correction steps, scan limits and overlap restrictions. Automatic cut detection runs during tracking only.

Version 0.1.7 adds the custom export panel, size and timing presets, software and hardware encoder selection, audio and metadata options, progress estimates and process control. No new runtime files are needed. The default remains a numbered copy in the source folder.

Version 0.1.8 adds persistent batch processing. Use Export settings and Batch to queue the current source and add matching files. Queue in the header opens saved history and pending jobs without needing the original editor session.

Version 0.1.9 adds settings and one optional LaMa artifact. 

Version 0.2.0 adds opt-in CPU LaMa still-image preview, comparison, export, saved profiles and batch jobs. The older model remains accepted. New downloads favor the smaller input tensor.

Version 0.2.1 adds clean-frame video restoration, masked Fill smoothing and experimental DirectML for still images. CPU remains the default.

Version 0.2.2 adds optional background translation estimation to the clean-frame workflow. The tracker preserves independent destination and source paths. No additional runtime files or models are required.

Version 0.2.3 adds opt-in similarity registration for clean frames. Use it for gradual uniform zoom and in-plane rotation. Windows x64 is cross-compiled. Native Windows playback, GPU inference, real camera footage, resource use and DPI behavior need device testing.

Version 0.2.4 adds local perspective alignment to Motion for clean-frame repair. It targets single flat surfaces with visible texture around the selection. Changing depth, rapid camera movement and occlusions require review. Actual Windows playback and real camera footage remain unverified.

Version 0.2.5 adds bounded reacquisition to foreground tracking only. The original grayscale template is scored against a local grid. Separate peaks within the ambiguity margin block acceptance. After loss, constant velocity predicts a search centre up to 48 review pixels from the last location. A 49 × 49 grid is reused. Two consistent samples must pass a tighter quality threshold and lie within 12 pixels per axis of prediction. No dense flow or adaptive template is used. A failed recovery ends the region at the first lost sample.

Version 0.2.6 improves previous/next source frame seeking. The synthetic suite checks a 21-second gap in both directions, decoded luma at ten-hour timestamps in a sparse fixture and a variable-rate trim beginning at 160 ms. The four output timestamps are 0, 40, 240 and 440 ms. This does not measure sustained playback over ten hours.

Version 0.2.7 adds opt-in two-colour Eco fitting on stationary video regions. The 320 × 180 synthetic H.264 fixtures use a varying flat background. Over 36 frames the mean absolute channel error in sampled interiors fell from 24.937 to 1.525 and 19.794 to 0.942 on two coloured rectangles. The dark outline and white centre fell from 34.400 to 1.269 and 55.381 to 1.140. These results exclude transition edges. They do not predict performance on textured footage.

Version 0.2.8 adds manual Unblend opacity keys independent of position tracking. A moving white mark at 40% peak opacity was tested on a 320 × 180, 20 fps synthetic clip. The 0.3–1.9 second trim preserved 32 frames. Across 92 sampled restored or protected points, mean absolute channel error was 0.370 on the 0–255 scale. Four visibly marked points inside the skipped interval were checked separately for preservation. Real footage still needs review.

Version 0.2.9 adds automatic detection of gradual changes in Unblend opacity. On the synthetic moving mark, the scan found the four expected corners at 200, 700, 1200 and 1700 ms for both the complete video and a restricted scan. A PV09 reload and 32-frame trimmed export retained the earlier 0.370 mean channel error. On a 25 fps H.264 dark mark against a changing background, the maximum difference from the known visibility was four percentage points. These synthetic checks do not establish accuracy on natural footage.

Version 0.2.10 adds frame-by-frame detection of abrupt visibility changes for Unblend. The synthetic moving-mark test uses variable frame spacing, an 80 ms dropout, an existing manual skip and an In/Out scan. It verifies PV08 reload, paused comparison, all 13 hidden frames in 15 fps review and a 38-frame trimmed export. A regression at review time 0.733 s was reproduced before the playback fix. Native Windows launch, sustained high-frame-rate review and natural footage remain unverified.

Version 0.2.11 combines fades and abrupt changes in one source-frame scan. The moving VFR test recovered seven opacity keys on both a full scan and a 120–1800 ms scan, preserved the manual 400–480 ms skip and detected the 760–840 ms dropout. The comparison test checks 13 absent frames pixel for pixel and verifies 38 frames after a PV09 reload and trimmed export. The fixture uses synthetic footage. Natural backgrounds and sustained Windows playback still need review.

Version 0.2.12 adds src/opacity_graph.rs, an iced canvas in Motion. It clips the key curve to In and Out, overlays protected gaps and sends GoTime or AdjustLevel. A drag holds the initial key list and previews a local copy until release. The editor checks region, timestamp and previous value before committing. No profile or export format changes. Test native Windows pointer capture, scaling and densely packed keys. Existing f32 seek limits apply.

Version 0.2.13 adds a bounded millisecond view in src/opacity_graph.rs and a full-range overview. Motion navigation keeps the window outside edit history, keyed by region index and source bounds. Media and profile loads reset it. The graph now supports skip-only regions. The 100 ms minimum span helps separate dense keys. Narrow markers are widened for visibility. Native Windows interaction, high DPI and long-file f32 seek precision still require review.

Version 0.2.14 adds right-button retiming to src/opacity_graph.rs. A local curve copy previews horizontal movement. The release action in src/motion_ui.rs checks the active region and original key, then uses the same timestamp limits as the preview. Timing edits preserve adjacent keys, position and gaps. Check native Windows capture, focus loss and high-DPI snapping. Snap targets use the existing millisecond conversion of the f32 playhead. No automatic frame quantization or profile changes.

Version 0.2.15 adds src/opacity_graph/skip.rs for previewing and editing half-open skip ranges. Both Fill and Unblend share the existing zoom window. Motion::unprotect subtracts an interval from the skip list and checks the 32-range limit before assignment. SkipSpan validates region and window before committing, leaving other motion fields intact. Device checks remain for mouse capture and high-DPI input. No new dependencies or profile fields.

Version 0.2.21 adds configurable review rates and preview dimensions under Performance. The renderer, FFmpeg filters, source clock, UI timer and Windows PCM monitor use the chosen playback rate. Old settings default to 15 fps and 1280 pixels. The test.sh review fixtures compare 15, 24 and 30 fps output against alternating source opacity keys and exercise three size limits. Verify physical display cadence and sound on Windows.

Version 0.2.20 combines AI performance work and release preparation.

- src/ai/history.rs limits retained pixel data to 12 MiB per video worker. The cache is scoped to a fixed export plan, keyed by region index, position, pose, context and source bytes. Motion.temporal is opt-in for LaMa, persisted through the existing PV10/PV11 temporal field. Single-frame previews remain independent.
- src/ai/benchmark.rs runs the installed model on a synthetic 640 × 512 image. In one Linux run with ONNX Runtime 1.22, a 512 model and two CPU threads, setup took 16.92 seconds. The first and warm repairs took 15.30 and 13.72 seconds. Process peak was 916 MiB. Mark MAE was 0.70. No child processes were needed. These measurements do not predict Windows speed or whole-video memory.
- The standard release contains no model weights or FFmpeg. The two runtime hashes and the local default model matched the pinned values. The Windows GNU dependency list was compared to Dependency-Notices.txt. Release signing is an owner step using Sign-Release.ps1 after native checks. The provided binaries are unsigned.

Version 0.2.19 combines the editor, timing and tracking batches.

- Focus loss pauses review without deleting an unfinished polygon. The reconnect action starts a new monitor and decoder. Speed-dependent hold and discard thresholds account for the review cadence.
- Frame events and export ranges use f64 seconds. FrameIndex searches integer microsecond times with a small first window to handle high frame rates. The slider and reported duration retain f32 compatibility. Queue persistence retains millisecond units.
- PV11 adds a per-region count and triples after opacity data and before position keys. Each triple has source milliseconds, scale percent and angle in degrees plus 90. All fields use little-endian u32. Only LaMa regions use the new track. The renderer inverse-maps the original mask at the interpolated pose.
- Run test.sh with Rust, Python 3, FFmpeg and FFprobe. The new lossless fixtures cover 1000 fps after a 25-hour jump and 30 degrees of rotation with 25 percent growth followed by a cut.

Version 0.2.18 combines three batches.

- src/ai/tiles.rs applies a half-input stride with overlapping tapered weights. All passes read the same unmodified frame. Dense tiles and oversized grids use the existing context crop. At most 12 grid cells and 2 million accumulator pixels are eligible. A 4-channel f32 accumulator can occupy 32 MB. Inspect real texture and seams at image edges.
- src/ai/video.rs serializes model access, decodes at the selected output cadence, applies active regions in order and pipes RGB to src/encode.rs. Audio is mapped from the original input. Compare and stepping are single-frame. Test real_video separately from real_inpainting because they share a process-wide model configuration. PV10 extends PV09 timing with AI treatment tags. Older formats are still supported. Frame independence can cause flicker. Source-rate passthrough and temporal models remain open.
- src/tracking.rs extends the search around the predicted center after steady motion, without losing the original window. The 16 to 28 pixel sprint fixture checks acceleration. src/media.rs splits comparison scanlines into their final frame buffers to avoid one full intermediate. Exact duplicate reuse is bounded to the previous input and output for frames up to 2,097,152 pixels.
- Existing native Windows, DirectML and release signing checks remain. Cross-building and running on Linux do not validate device behavior.

Version 0.2.17 combines AI capability checks and release preparation.

- src/ai/probe.rs runs an embedded 4-value ONNX graph with CPU, then DirectML on Windows with CPU fallback disabled for the probe only. Settings starts the test on its existing worker. No weights or network are required. Actual LaMa inference retains fallback. Verify on a physical adapter before claiming acceleration.
- Large regions use bounded area averages in src/ai.rs. No second coverage copy is needed at zero feather. Sparse masks retain forward projection. Run real_backend and real_inpainting separately with the matching ONNX library beside the test executable. The large fixture uses an 800 × 500 sparse selection. Process RSS includes the test harness and is not a production memory guarantee.
- Check-Windows.cmd covers keyboard opacity and sampling. Verify-Windows.cmd reads the SHA-256 manifest. Build.cmd now stages both commands and the console runner. Dependency-Notices.txt indexes 149 normal Cargo dependencies for the Windows GNU build. Regenerate the inventory when changing targets or versions. The inventory is not a redistribution clearance. The release remains unsigned and excludes models and FFmpeg.

Version 0.2.16 combines work across three roadmap areas.

- Editor performance. src/editor.rs limits the RGBA display copy to 2,097,152 pixels with maximum-alpha blocks. The 7680 × 4320 fixture uses 8,294,400 display bytes instead of 132,710,400. These figures describe one buffer, not total application RAM. Check-Windows.cmd runs selected tests from the Windows release test executable. Rebuild that executable with cargo test --release --locked --no-run and copy the reported binary to Checks/PixelVoidChecks.exe. Verify live Windows DPI, focus, resource use and speaker output on hardware.
- Playback. src/media.rs starts the clock on first decode and resets the origin when more than one review interval behind. Time-dependent patches render before rate conversion. A 30 Hz fixture alternates opacity each source frame. Clock tests cover all four speeds. This does not remove the f32 playhead limit, guarantee real-time playback or measure audio drift on Windows.
- Tracking. src/tracking.rs checks the last five positions for four consecutive 100 ms deltas within one review pixel of the latest delta per axis. Extended scans cap prediction at 96 pixels, retain the initial template and tighten acceptance from 700 ms onward. The 1.7 s deadline includes confirmation. A synthetic 1.3 s obstruction recovers, a two-sample decoy fails and a cut ends tracking. No foreground scaling, rotation or optical flow is implied. Validate on real footage.


## Architecture

- src/fade.rs shares native timestamp extraction, cropping and per-frame measurement between on/off and mixed scans. Mixed mode splits samples at hidden frames and protected spans. It simplifies each visible run independently to a tolerance of two percentage points. It rejects isolated visible frames, less than 20 points of total variation, unclear measurements and results beyond existing profile limits.
- src/main.rs handles the combined result in one history transaction. No new persisted fields are needed. A fully binary result uses the skip-only path. A curve without additional gaps uses the existing fade path.


- src/fade.rs shares selection validation, crop coordinates and opacity estimation with the fade scanner. The on/off path reads one cropped RGB frame at a time, retaining up to 3,000 measurements and corresponding timestamps. FFmpeg preserves source PTS and reports microseconds through showinfo. The worker rejects mismatched frame counts and non-increasing millisecond timestamps. Levels of 10% or less are hidden and 85% or more are visible. Intermediate levels stop the scan. Existing skips exclude samples. A cloned motion record merges new ranges before a single history commit.
- src/media.rs evaluates timed overlays before the 15 Hz review conversion for plans with skipped ranges. This can increase decoding and processing load. Other review plans retain the early frame-rate conversion. The profile layout is unchanged.


- src/fade.rs streams cropped RGB samples from FFmpeg at 10 Hz. The crop follows the source-time position curve. Only one frame buffer and one effective mask are retained. Spatial sampling uses a grid targeting roughly 16,384 points. The estimator projects each observed RGB difference onto the expected difference at peak opacity. It rejects weak contrast, off-colour samples, insufficient consensus, constant levels and large single-step jumps. The median gives the visibility percentage.
- The worker skips protected samples, simplifies the curve within two percentage points and drops redundant endpoint holds. It returns at most 128 keys in one event. src/motion_ui.rs starts the scan only on regions without keys. src/main.rs commits one history entry. Position keys and skip ranges are preserved. Playback, export and batch continue to use PV09. src/media.rs shares the temporary filter script helper between long scan paths and exports.


- Motion.levels stores up to 128 sorted keys per region. Each carries absolute source milliseconds and a percentage of peak opacity. The UI rounds interpolated levels for display. The FFmpeg graph interpolates the multiplier on the source clock, then quantizes the scaled mask to eight bits before applying inverse blending. Work is limited to the crop. Constant-opacity regions use the existing path.
- PV09 extends PV08 immediately after each region's gap list. A little-endian u32 count precedes pairs of u32 milliseconds and u8 percentage. Loading rejects oversized lists, duplicate or unsorted times, times beyond the source and values over 100. Profiles without fades retain their earlier formats.
- The stationary mask overlap check allows separate fades on disjoint unfeathered Unblend masks. Position tracking, background alignment, region timing and opacity remain independent. New opacity keys disable flicker reduction. Fill and clean frames ignore opacity keys.


- src/eco.rs shares the existing 8–18 sample pass and border prediction. Pair mode bins candidate RGB values in a 16 × 16 × 16 histogram and refines two separated peaks twice using per-channel medians. Each needs at least 16 pixels and 5% support. Each accepted pixel belongs to one group only. The two estimates use separate peak opacity normalization and share a confidence view. No model downloads are needed.
- src/main.rs commits two adjacent stationary regions to one history entry. The 24-region limit and 16 MP mask budget still apply. Existing profiles, rendering, export and batch use the resulting regions unchanged. src/check.rs covers profile round trips, excluded pixels, comparison, cancellation and full-length video output.


- src/seek.rs reads normalized PTS using FFmpeg copyts, start_at_zero, settb=AVTB and showinfo. A background reader drains stderr as the worker monitors cancellation. The active video owns one page of up to 512 integer timestamps. Opening another video resets it. Only a page covering the playhead can supply a cached neighbour. Preview decoding still runs on every step. The scan windows expand from half a second up to 120 seconds.
- src/main.rs uses the original cached frame time for paused rendering and the timeline. If the cached page reaches beyond the reported end, the open timeline extends to the observed frame end. This correction is local to the open video. Reopening or batch loading reads the original container metadata again.


- Motion.gaps stores sorted, disjoint half-open source millisecond ranges, shared until edited. FFmpeg disables the final overlay in each gap for all repair modes. Moving a gap edge leaves both position keys and clean-frame transforms intact. The 10 Hz scan cannot identify sub-sample boundaries.
- PV08 extends the PV07 header for each region with a little-endian u32 gap count followed by u32 start/end pairs immediately before the key lists. Reject more than 32 ranges, non-increasing or touching ranges and times outside the video. Without gaps the writer still selects the earliest compatible version.
- test.sh exercises a crossing, disappearance, duplicate mark, hard cut, seek, profile round-trip, damaged data, full RGB preview checks and trimmed output. The Rust suite also covers edits, undo and batch timing.


- src/tracking.rs uses a common weighted least squares solver for similarity and planar registration. Perspective mode estimates eight geometric parameters and one brightness offset from a narrow band outside the selection. It requires useful gradients in four quadrants and a 12 × 12 review region. Matching starts near the original translation. Both advanced modes verify the residual after convergence and stop after at most 12 iterations.
- src/selection.rs bounds the padded crop using coefficient extrema over the whole track. src/media.rs evaluates the local homography on the cropped reference before mask blending. The destination selection retains its shape. This is a single plane per region. Dense flow, automatic occlusion handling and generative video inpainting remain open.
- src/profile.rs writes PV07 when a region uses perspective and there are no skips. It adds two little-endian u32 list counts after the PV06 matrix count and two lists after the original matrix keys. They contain the second matrix row and normalized denominator coefficients. Each key contains a millisecond timestamp and two fixed point values scaled by 100000. The first value in the second row and both denominator coefficients are biased by 1. The first matrix row uses the PV06 sign convention. Each list is limited to 512 keys. Position and timing edits clear alignment.
- test.sh generates two opposing planar transformations, independent foreground motion and a hard cut. The checks compare preview and trimmed export pixels against the known clean background, reload profiles, reject out-of-range coefficients and verify timing. These are synthetic tests only.


- src/tracking.rs initializes from the existing translation search, then estimates horizontal and vertical displacement, uniform scale and rotation from a ring outside the mark. A brightness offset assists matching only. Each sample uses robust weighted least squares with up to 12 iterations. Each matrix component is bounded to 0.25 either side of identity. Failures can shorten Out. The similarity mode remains a separate option.
- src/media.rs pads the swept reference, crops to the local patch, then applies a bilinear FFmpeg geq transform before mask blending. Source positions and matrix coefficients interpolate in source time. Simplification limits key count and expressions are evaluated once per scanline per channel. The pan path bypasses this resampling stage.
- PV06 adds a u32 matrix count immediately after the PV05 source count per region. Matrix keys follow source keys. Each triple stores milliseconds, a multiplied by 100000 and (1+b) multiplied by 100000 for the matrix [[a,-b],[b,a]]. With matrix keys, reference positions use 1/256 pixel units. Other positions retain whole pixels. The reader checks key order, counts, coefficient limits and space for padding. Editing timing, position or reference clears the transform.
- test.sh includes opposing zoom and rotation directions with a moving mark and a scene change. It compares 24 by 16 interior pixels per active test frame against the unmarked synthetic background, checks profile round trips and invalid coefficient rejection, and verifies a trimmed export. Synthetic evidence only.


- src/tracking.rs align decodes one grayscale reference and streams successive grayscale samples at 10 Hz for up to 48 seconds. It matches a 14-pixel context ring with a two-pixel gap outside the selection, tests ambiguity and refines translation with one Lucas-Kanade step. The first search radius is 32 review pixels and subsequent searches use 12. Weak matches or likely cuts shorten Out after two or more good samples. Earlier failures leave the edit unchanged.
- Motion.source_keys stores absolute positions within the reference. src/media.rs extracts the bounding crop of the source path and evaluates that path separately from the masked destination. Linear interpolation holds the last sample through the final fraction of a second. src/profile.rs adds a u32 source count after the PV04 reference field in every PV05 region. Destination keys precede source keys. Both lists are bounded by 512 entries. Batch reuse assumes matching shot motion.
- The synthetic pan fixture in test.sh moves the object and background separately at 10 fps. src/check.rs checks the repaired interior against the known translated clean frame, an unaffected pixel, PV05 loading, a 1.5 second cut and a trimmed export. Tests on handheld footage and Windows remain open. This translation path remains available separately.


- src/motion_ui.rs sets a per-region reference time with history. src/profile.rs writes PV04 when required. Each PV04 region adds a little-endian u32 timestamp after the temporal flag. The maximum u32 means absent. src/media.rs extracts one temporary RGB crop per reference per render, repeats it using the current frame clock, evaluates key positions, applies the mask and gates the final overlay. A 16 MP limit applies to each swept rectangle. A long seek may delay cancellation. Use manual In and Out points to protect scene boundaries. A clean frame can also be used without registration. Video generation with AI remains open.
- Settings stores gpu_ai, initially false. The DirectML path uses the default adapter, sequential execution and disabled memory patterns. It requires a system DirectML DLL. The Windows runtime is from Microsoft.ML.OnnxRuntime.DirectML 1.22.0, win-x64. The separate DirectML redistributable is excluded. A successful session does not measure adapter usage. Test on Windows before relying on this option.
- test.sh includes a striped background, moving opaque mark, feathered comparison, clip starting after the reference and a scene change at 1.5 seconds. src/ui_tests.rs checks reference history and method changes. Native Windows GPU, DPI and memory usage remain unverified.


- src/ai.rs dynamically initializes the pinned ONNX runtime beside the executable through ort 2.0.0-rc.10. The Windows DLL hash is checked first. Telemetry is disabled. The model is verified before creating a session. A mutex serializes AI processing. A reusable session is opt-in. Cache invalidation checks model path, size, modification time, GPU preference and thread count. RunOptions termination monitors cancellation during inference. Initial session construction can delay cancellation.
- Each AI region gets a square crop with context, reflected image boundaries, a binary model mask and a native-resolution composite mask. Maximum native object extent is three quarters of the model side. Larger regions use uniform reduction, forward mask projection and bilinear output sampling. FFmpeg handles any conventional regions first. Comparison keeps the original. src/encode.rs accepts RGB frames through a pipe and reuses staging and no-overwrite publishing. Source metadata is not forwarded by this RGB pipe.
- src/profile.rs uses PV03 for still profiles containing AI with treatment code 2. PV01 and PV02 remain readable. src/settings.rs includes keep_ai, disabled by default. runtime-win-x64 contains the Microsoft release DLLs, privacy and licence files copied by Build.cmd.


- src/settings.rs separates editable preferences from saved defaults. Serde JSON loading rejects invalid ranges and duplicate shortcuts. Save writes a synced temporary file and renames it. Media filter threads use an atomic value. Cache limits are per browser.
- src/models.rs handles local verification, staging, offline imports, file locking, HTTPS transfers through the system curl client and bounded worker messages. RustCrypto SHA-256 checks the pinned artifact. Windows system queries use windows-sys for capacity and memory. Model management loads no inference session.


- src/batch.rs owns queue state, messages, layout and scheduling. It checkpoints a versioned PVQ1 manifest through a synced temporary file and rename under an exclusive per-user file lock. Separate .pvoid snapshots reuse the existing profile validator. Waiting jobs are recorded as running before starting a worker. A saved running state reopens for review. An interrupted encode must restart. A damaged manifest is rejected. Queue paths and options are local data.
- Each worker probes its source with the existing first-frame loader, checks the profile, then calls the normal encoder. Bounded channels carry progress and terminal messages. UI polling is enabled during active jobs. A 256-entry cap includes retained history. The UI builds 16 rows per page. Profile and checkpoint writes use the UI thread and can stall on slow storage.


- src/export_ui.rs owns export choices, the folder-only browser mode and progress view. FFmpeg encoder discovery runs on demand. Settings last for one panel session.
- src/encode.rs takes the restoration plan, appends final scaling and timing filters, and starts FFmpeg in an exclusively created staging directory. Two readers drain progress and errors. A worker checks cancellation and pause every 60 ms during encoding. Windows pause and resume use the native NT process calls on the owned FFmpeg handle. Unix tests use STOP and CONT. Closing waits for cancellation. A hard link publishes the completed file without replacement. An exclusive copy handles linkless filesystems.


- src/motion_ui.rs handles key editing, region times and tracking jobs. src/selection.rs interpolates absolute millisecond keys. src/media.rs uses balanced expressions in FFmpeg crop and overlay filters with the seek offset restored. Temporal filtering runs on the corrected crop before compositing.
- src/tracking.rs streams two grayscale buffers at 10 Hz. A local search compares sampled luminance to the first template with a brightness adjustment. One Lucas-Kanade step refines translations on downscaled frames. A frame difference heuristic flags abrupt cuts. A cleanup pass removes isolated one-pixel reversals and redundant collinear keys.

- src/eco.rs predicts a background from a two-pixel border. For video, 8–18 time samples are streamed into per-pixel statistics. The fit uses changes in the background to separate opacity and colour. For stills, a weighted least-squares fit estimates where colour rays converge. Insufficient variation, inconsistent colour and weak signals can reject a fit. Noise guard acts on the inferred mask. The upper two percent of nonzero alpha values are clipped to a robust peak, adjustable up to 90 percent. This is approximate reconstruction.
- src/profile.rs reads and writes PV01 static profiles and PV02 profiles with region timing, temporal flags and key lists. Files have a frame size, region count, active index and one entry per region. Each entry contains bounds, treatment fields, bitmap dimensions and optional 8-bit samples. New writes use exclusive creation. Readers constrain dimensions, lengths and cumulative bitmap size. There is no checksum.
- src/main.rs owns the Iced application, inspector, range controls and cancellable worker channel. Timer subscriptions run while jobs or thumbnails are active.
- src/editor.rs shares source coordinates across custom image layers, Iced canvas gestures and comparison clipping. Selection overlays reuse image handles for unchanged masks.
- src/selection.rs stores rectangular bounds and optional shared grayscale buffers. It handles polygon scan conversion, brush stamps, morphology, feathering and history.
- src/media.rs builds FFmpeg graphs for preview and export. Overlapping rectangles with matching settings form groups with maximum mask coverage. Conflicting overlapping treatments return an error. Unblend uses cropped LUT filters. Fill runs delogo on the bounding rectangle plus a one-pixel margin and uses maskedmerge for irregular shapes. A paired comparison stream comes from one decoder. Mask files live in the temporary directory during processing.
- src/audio.rs starts a bounded 48 kHz stereo PCM pipeline on demand. TinyAudio 1.1.0 is included under third_party with a Windows-only manifest and local changes to DirectSound resource cleanup and wait timeouts. See its MIT licence. Other platforms do not enable the audio controls.
- src/browser.rs and src/gallery.rs handle folder filtering, nudging and the 48-entry thumbnail cache. src/check.rs and test.sh exercise FFmpeg. src/ui_tests.rs exercises state transitions and offscreen Iced rendering.

## Verification and limitations

Windows GNU x64 release cross-compiled with Rust 1.94. Linux synthetic tests cover PNG preview/export, portrait MP4, shape estimation, clip duration, AAC presence, masks, overlapping regions, morphology and paired playback. Rust tests include offscreen Tiny-skia rendering at five scale factors. Native Windows input, Segoe UI, DPI changes, device performance, memory and long 4K jobs remain unverified. There is no RAM benchmark or guarantee.

Limits are 24 regions, 8 MP per new brush/polygon or eraser operation, 16 MP total stored bitmap samples per scene, 16 MP per merged masked crop, 64 history states subject to a 48 MiB past bitmap budget. The budget excludes current buffers, display handles and FFmpeg. Large masks can stall editing. Comparison accepts up to 8192 pixels wide and 25 MP per source frame. Paired preview uses more memory. Fill needs a one-pixel border. Large or overlapping Fill boxes may smear texture. Different settings on overlapping feathered boxes are conservatively rejected. The legacy Learn logo shape option needs one plain white/black video rectangle. Eco estimation uses the active region and requires a clean surrounding border. Undo stores region snapshots. Slider changes alone do not generate undo steps. The old temporary learned mask is invalidated by geometry edits. Eco masks are editable region bitmaps. The confidence view is temporary. A saved mask flattens selections before feather or learning. No persistent project sessions.

## Reproducible restoration checks

Run bash test.sh on Linux. The compressed fixture uses a 320 × 180 H.264 video, 36 frames at 12 fps, a changing flat gray background and two stationary RGB (210, 65, 130) patches at 35% and 18%. The detected colour was (205, 59, 126) and peak opacity was 36%. In the two marked interiors, mean absolute error per 8-bit channel against a clean background pixel from each input frame fell from 18.747 before correction to 1.454 after export. This excludes patch edges and is specific to this synthetic fixture and FFmpeg build. A separate 30% RGB (40, 200, 80) overlay on a synthetic gradient PNG gave (39, 198, 78) at 31%. Neither test establishes real-world performance.

Motion checks use a 20 fps synthetic mark with a cut at 1.50 s, a trimmed export spanning 0.20–1.80 s and a region starting at 0.30 s. Checks include masked previews and profile round trips. On a separate pulsing grayscale patch, mean absolute successive brightness change at the center fell from 6 to 2 on interior frames. This checks smoothing only. Real scene detail may also be softened.

The 0.1.7 tests require Linux FFmpeg with libx264, libx265, libaom-av1 and AAC, plus FFprobe. A synthetic 320 × 180 clip is exported at 160 × 90 and 30 fps. Tests inspect all three video codecs, mute, metadata, audio packet hashes, invalid and duplicate names, pause, resume and cancellation. The folder picker and export panel are covered by state and offscreen tests. Hardware encoding, native Windows pause/resume, linkless drives and long-job estimates need device tests. Process suspension holds encoder resources and cannot resume across application restarts.

Batch validation uses cargo test --release --locked with FFmpeg on PATH. It covers two concurrent same-name images, a video, a dimension mismatch, verified pixel recovery, retry, manifest reload, review of an interrupted record with an existing output, history clearing and lock exclusion. Interruption is simulated by replaying a running record. Native Windows file locks, power loss, high concurrency on low-memory devices and large 4K queues remain untested. Cancellation can wait for the initial media probe. No frame-level resume or background service.

The 0.1.9 test suite checks settings, corrupt preferences, key reassignment, failed model import, an FFmpeg probe and offscreen settings views. To run the separate network test, set PIXELVOID_LAMA to a valid pinned FP32 file and run cargo test --release --locked models::tests::real_model -- --ignored. It imports and verifies the model, detects a modified byte sequence, stages a partial copy, exercises cancellation, fetches the final MiB over HTTPS, verifies repair and removes the test copy. Native Windows curl, GPU devices, storage queries and DPI changes have not been tested here.

For the opt-in CPU integration test, place the matching ONNX Runtime 1.22.0 shared library beside the test binary (target/release/deps/libonnxruntime.so on Linux). Set PIXELVOID_LAMA to the full local model path and run cargo test --release --locked ai::tests::real_inpainting -- --ignored --nocapture. Use the 512 version for the separate network repair test. On a 1280 × 720 synthetic solid background with a 44 × 28 white patch, the mean absolute channel error inside the patch fell from 147 to 1.094 with the 512 model and 1.115 with the 1024 model. Exact comparisons check every unselected pixel including a hole in the mask, preview versus saved RGB, hybrid processing, profile round-trip and session release. These results do not predict performance on natural photographs. No native Windows inference or peak RAM benchmark was performed.

## 0.2.22

The tracker uses a 3.3 second ceiling for steady movement, including five confirmation samples for prolonged gaps. The LaMa pose search covers ±90°. Profiles only switch to PV12 when necessary. AI history uses a bounded per-pixel patch search after global tracking. The UI retains a double precision drag target. The offline diagnostics entry point shares the model manager and benchmark code.

Generated Linux checks cover 12 review combinations, a 25-hour timestamp discontinuity at 1000 fps, 70° rotation with zoom, a 2.6 second occlusion on textured H.264 and short false matches. The discontinuity test does not simulate 25 hours of continuous playback.

## Validation and longer-term work

1. Check Windows DPI, focus, rapid editing, assistive technology, F11, speaker changes and long playback drift on target machines.
2. Run Check-Windows.cmd --report with the model installed. Profile CPU, DirectML, tile seams, mixed resolutions and large masks against representative user footage.
3. Evaluate prolonged occlusions, shadows, compression, overlapping marks, fast cuts and nonrigid motion on real clips. The bounded patch search cannot handle large deformations or unrestricted rotation. Verify unusual container metadata.
4. Keep model weights separate. Confirm redistribution rights before bundling new assets or distributing commercially. Publisher signing requires the publisher’s certificate.
