# PixelVoid change history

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

## 0.2.33 · 30 December 2026

- Added confirmed wide-jump tracking and interpolation between consistent motion estimates.
- Extended source recovery to multiple isolated regions, including small background rotations and scale changes. Conflicting donors are left to LaMa.
- Added explicit Source timing to LaMa export for variable frame rates with compatible CPU codecs.

## 0.2.32 · 30 December 2026

- Added native F9 keyboard controls for file paths, rectangles, treatment, exports, model settings and queue actions.
- Added optional learned three-frame fusion, bounded forward background recovery and PV13 persistence for direct and queued exports.
- Development build. Tests deferred.

## 0.2.31 · 30 December 2026

- AI smoothing can recover exposed background from the prior source crop before LaMa inference on unfeathered masks.
- Added motion search up to 24 pixels per axis with neighboring vector agreement and blending across up to three repairs within the existing cache budget.
- Development build. Tests deferred.

## 0.2.30 · 30 December 2026

- Added an F1 command menu with live search, keyboard navigation and context-sensitive results.
- Added an optional F10 title bar with window actions and a native controls switch.

## 0.2.29 · 30 December 2026

- Added undoable current-frame shadow and outline detection for fixed Fill and LaMa selections.
- Added bidirectional patch matching for temporal LaMa repairs, with limits on motion and mask crossings.

## 0.2.28 · 30 December 2026

- Extend masks toward a shadow for Fill and LaMa. The inspector shows mask dimensions and tracking restrictions.
- Compare cached model input in place and reuse repair buffers on matching frames.
- Added a PixelVoid icon and optional per-user Windows installer.

## 0.2.27 · 30 December 2026

- Added batch source search, status filters and bulk requeue for matching failed jobs.
- Track new cancellations as interrupted for individual review.

## 0.2.26 · 29 December 2026

- Added active time, render speed and a rolling estimate for direct exports, samples and individual batch jobs.
- Excluded confirmed pauses from AI export timing and reduced progress messages during fast renders.

## 0.2.25 · 29 December 2026

- Added 3-second and 10-second test exports within the selected range.
- Show the sample size, output path and estimated size for the full selection.

## 0.2.24 · 29 December 2026

- Added Compact, High quality, Master and Reuse last to video export.
- Added target MB to bitrate conversion and cached FFmpeg encoder discovery across export sessions.

## 0.2.23 · 29 December 2026

- Added optional lossless RGB H.264 masters to the export panel and batch queue.
- Added encoder availability and trimmed pixel preservation checks. Standard H.264 remains the default.

## 0.2.22 · 29 December 2026

- Extended LaMa tracking to ±90° and added PV12 for wide rotations.
- Added longer recovery for steady motion, extra confirmation after prolonged gaps and local motion matching in temporal repairs.
- Increased playhead precision and protected the end of dense video timelines from duration rounding.
- Added an optional offline hardware report and expanded playback, profile and tracking checks.

## 0.2.21 · 29 December 2026

- Added 15, 24 and 30 fps playback and selectable 720, 1280 and 1920 pixel long-edge limits.
- Updated playback timing, audio monitoring and comparison to use the selected rate. Kept paused frames at source resolution.
- Added tests for migrating old preferences, variable review rates and preview dimensions.

## 0.2.20 · 29 December 2026

- Added a full LaMa benchmark for CPU and DirectML, with setup, first and warm repair times, test accuracy and process peak memory.
- Added optional two-frame smoothing for AI exports, local reuse of identical model crops and video decode buffer reuse.
- Improved secondary text contrast. Added F2, F3, F4, F6 and F8 editor shortcuts.
- Added START-HERE.txt, extended Windows diagnostics and manifest checks, and included an optional signing script in the source.

## 0.2.19 · 29 December 2026

- Split the timeline and playback controls. Preserve polygon points on focus loss, pause playback and allow audio reconnection. Adjust the audio timing allowance to playback speed.
- Preserve precise source timestamps through stepping, preview, trim selection and export. Add a 25-hour Matroska timestamp test.
- Add optional rotation and uniform scale tracking for LaMa video regions, transformed masks, on-canvas overlays and PV11 profiles. Repeat-frame reuse checks the pose as well as the position.
- Expand Windows offline checks. Native display, audio and GPU validation still require a Windows system.

## 0.2.18 · 29 December 2026

- Added automatic overlapping LaMa tiles for eligible large regions, with bounded blending and a single-pass fallback for dense masks.
- Added experimental per-frame LaMa video preview, comparisons, export and PV10 profiles. Original audio remains available. AI export uses a fixed frame rate.
- Added velocity prediction to the ordinary tracking search. Split comparison frames during decoding and reuse exact duplicate AI frames within a fixed cache budget.
- The LaMa model is still optional and distributed separately. No new DLLs are required.

## 0.2.17 · 29 December 2026

- Added an offline CPU and DirectML operation test under Settings → AI models. Both Windows runtime DLLs are checked before loading.
- Added bounded area sampling for large LaMa crops and eliminated the spare mask copy when feathering is zero.
- Added text-field navigation and keyboard opacity controls. Included a dependency notice inventory, file checksums and Windows verification command.
- No model weights or FFmpeg are included. Existing projects and profiles remain compatible.

## 0.2.16 · 29 December 2026

- Capped each display mask at 8 MiB of RGBA pixels. Retained the full source mask for edits and export. Added optional Windows checks.
- Started playback pacing at first decode and rebased after stalls. Timed corrections use source timestamps before 15 fps sampling.
- Extended recovery after steady movement, with three confirmations for longer losses. Uncertain spans remain protected and cuts stop the scan.
- No changes to profile format, runtime libraries or model requirements.

## 0.2.15 · 29 December 2026

- Added a zoomable skip timeline in Motion for Fill and Unblend. Drag to skip a range or right-drag to restore repair for part of a skip.
- Preview merged and split intervals before release. Each change supports undo and redo. Edits that would exceed 32 skips leave the original intervals intact.
- No changes to profiles, export format or runtime dependencies.

## 0.2.14 · 29 December 2026

- Right-drag an opacity key to change its timestamp. The graph previews the curve and shows both positions. Left-drag still adjusts opacity.
- Snap to the playhead within five pixels. Keys stop at the visible bounds and cannot cross or replace adjacent keys.
- Each timing edit supports undo and redo. Existing profiles and runtime dependencies remain compatible.

## 0.2.13 · 29 December 2026

- Added zoom, fit and playhead centering to the opacity graph. Click the overview strip to pan without seeking.
- Show skipped intervals even when a region has no opacity keys. Key navigation and skip jumps reveal off-screen targets.
- Cancel a pending key drag when the visible time window changes. No changes to profiles, export or runtime dependencies.

## 0.2.12 · 29 December 2026

- Added an interactive opacity graph with a playhead, key markers and protected intervals in Motion.
- Click to seek and drag a key vertically to adjust its strength in one undoable edit. A changed region or replaced key list cancels a pending drag.
- Existing profiles and runtime files remain compatible.

## 0.2.11 · 29 December 2026

- Added **Detect mixed changes** in Motion for video Unblend. One source-frame scan handles both fades and sudden disappearances.
- Each visible stretch gets its own opacity fit. Skips and opacity keys are committed as one undoable edit. Existing position keys and protected intervals are retained.
- Added a moving, variable-frame-rate test with a partial scan, short dropout, manual skip, profile reload, comparison playback and trimmed export. Added rejection and undo checks.
- Existing profiles, runtime DLLs and FFmpeg remain compatible.

## 0.2.10 · 29 December 2026

- Added **Detect on/off** to Motion. It checks source frames for sudden changes in the visibility of an Unblend mark. It follows the position path and adds editable skipped intervals in one undoable edit.
- Fixed a review timing error that could apply a repair to a hidden mark near a skip boundary. Playback now checks skipped intervals before conversion to 15 fps.
- Added tests for variable timestamps, a short disappearance, partial scans, protected pixels, cancellation, profile reload, trimmed export and undo.
- Existing profiles, FFmpeg and runtime DLLs remain compatible.

## 0.2.9 · 29 December 2026

- Added **Detect fades** to video Unblend regions. A local scan creates editable opacity keys from the selected colour, peak opacity, mask and surrounding pixels.
- The scan follows existing position keys and respects In, Out and skipped ranges. Uncertain estimates and cancellations leave existing edits untouched. The results use one undo step and the existing PV09 profile format.
- Added tests for a moving white mark, a compressed dark mark, invalid peak opacity, uncertain signals, protected gaps, profile reload, trimmed output and undo.
- No runtime or installation changes.

## 0.2.8 · 29 December 2026

- Added manual opacity keys to Motion for video Unblend. Fade masked or rectangular selections independently of their position keys.
- Source-time interpolation applies in preview, comparison, trimmed export and batch jobs. Fixed, disjoint two-colour masks can use separate opacity keys.
- Added PV09 for opacity keys and retained PV01 through PV08 reading. Runtime dependencies are unchanged.
- Added tests for a moving fade, partial masks, skipped intervals, profile corruption, undo, two-colour masks and batch timing.

## 0.2.7 · 29 December 2026

- Added **Detect two colours** to Eco estimation for fixed video marks. A shared sample pass estimates two colours and independent opacity masks.
- Both regions appear together in preview and save with the existing profile format. Switch with **Next** and undo the entire estimate in one step.
- Added checks for ambiguous colours, cancellation, undo, saved masks, protected pixels and 36-frame video exports with coloured shapes and outlined lettering geometry.

## 0.2.6 · 29 December 2026

- Frame stepping reads integer presentation timestamps in microseconds. A cache holds up to 512 nearby timestamps per open video. Steps can cross gaps up to 120 seconds and active searches respond to cancellation.
- The timeline displays milliseconds, carries rounding through minute boundaries and includes hours when needed. A scan can extend the open timeline if the container understates its duration.
- Added regression checks for sparse video, timestamps ten hours into a synthetic source, variable frame spacing after a trim, cached stepping and clock rounding.
- Profiles, runtime libraries and the FFmpeg installation remain compatible with 0.2.5.

## 0.2.5 · 28 December 2026

- Added short recovery after a weak or ambiguous match. Tracking checks the original mark against competing locations and requires two consistent samples before resuming.
- Added editable skipped ranges to Motion. Preview, comparison, trimmed export and batch jobs use the same source times.
- Added PV08 for profiles with skips and retained PV01 through PV07 compatibility. No changes to runtime requirements.
- Added synthetic tests for obstructions, disappearance, competing marks, profile corruption and clip timing.

## 0.2.4 · 28 December 2026

- Added **Align perspective** to Motion for clean-frame video repair on planar surfaces. The existing pan and zoom modes remain available.
- Added texture checks around the mask, conservative crop margins and early termination of iterative fitting after convergence.
- Added PV07 profiles for perspective. Older profile types remain readable. The runtime and optional models are unchanged.
- Added opposing perspective fixtures, masked preview and trimmed export comparisons against clean originals, malformed profile checks and tests for insufficient texture and margin handling.

## 0.2.3 · 28 December 2026

- Added **Align zoom and rotation** for clean-frame video repair. The existing pan option stays available.
- Preserved fractional source coordinates and applied bilinear resampling within a padded crop. Added safeguards for weak texture, unstable estimates and insufficient space.
- Added PV06 profiles, validation, undo support and tests for opposite directions of zoom and roll. Older PV01 through PV05 profiles still load.
- Kept the existing Windows runtime and optional model files.

## 0.2.2 · 28 December 2026

- Added optional background alignment for clean-frame video repair. A separate source path follows camera translation while the existing selection path follows the mark.
- Added early stops on weak or ambiguous matches, likely cuts and frame boundaries. Undo restores the previous path and range.
- Added PV05 profiles for aligned regions and retained support for PV01 through PV04. Kept the same runtime and dependencies.
- Added synthetic tests for independent motion, comparison, trimming, cuts, low detail, ambiguous repeated patterns, cancellation and history.

## 0.2.1 · 28 December 2026

- Restore video regions from a clean frame in the same file. Supports moving masks, timing, undo, redo, comparison and clip export. PV04 profiles record reference times. PV01 to PV03 remain readable.
- Apply five-frame flicker reduction to masked and feathered Fill regions before compositing.
- Added an experimental DirectML option for LaMa with CPU fallback. Updated both Windows ONNX Runtime DLLs. Extract the whole update.
- Added synthetic moving-object tests with a scene cut, profile and history checks, and a test of CPU fallback on Linux.

## 0.2.0 · 28 December 2026

- Added CPU LaMa restoration for still-image regions, including masked preview, comparison, full-size PNG, resized export and batch use.
- Added mixed-method PV03 profiles and support for both verified LaMa FP32 revisions. New downloads use the 512 input. The earlier 1024 model stays usable.
- Added a missing-model prompt, cancellation, session release by default and optional retention. Bundled Microsoft ONNX Runtime CPU with notices. Extract the full update for AI support.
- Added tests for real inference, protected pixels, hybrid composition, profile round-trips, source-resolution exports and model prompts.

## 0.1.9 · 28 December 2026

- Added a six-section settings screen with validated JSON preferences and reset. Added six remappable tool shortcuts.
- Connected browser, mask, brush, preview and export defaults. Added thumbnail and filter thread controls.
- Added Windows memory and drive information and an opt-in H.264 encoder probe.
- Added a LaMa FP32 file manager with local detection, resumable download, verified offline import, SHA-256 verification, repair and confirmed removal. No inference runtime or model weights are included.

## 0.1.8 · 28 December 2026

- Added batch import from the editor, multi-file drop, individual browser picks and all matching files in a folder.
- Captured independent profile and export settings per batch. Added safe numbered names for concurrent jobs with matching stems.
- Added a paginated queue, manual ordering, one to three workers, per-file and overall progress, cancellation, finish-active mode and retry.
- Added local history, exclusive queue ownership and recovery of interrupted jobs for manual review.
- Added synthetic image and video batch tests, recovery and profile compatibility checks and a compact offscreen rendering test.

## 0.1.7 · 28 December 2026

- Added the Export panel with an integrated folder picker, custom filenames, numbered copies, downscaling and frame rate choices.
- Added H.264, HEVC and AV1 selection, CPU quality or target bitrate, and NVIDIA, Intel and AMD paths when listed by FFmpeg.
- Added audio copy for full videos, mute, AAC and metadata controls.
- Added bitrate size estimates, live time and size projections, pause, resume and cancellation independent of FFmpeg progress output.
- Protected final filenames against concurrent creation. Added synthetic codec, stream integrity, pause and output safety tests.

## 0.1.6 · 28 December 2026

- Added independent motion paths, editable position keys, per-region In and Out, undoable forward tracking and optional local flicker reduction.
- Added grayscale template matching with local optical flow refinement on reduced frames. Stop on likely scene cuts or low confidence.
- Shared timed crop coordinates between preview and export, including trimmed clips and masked regions. Long filter graphs use temporary scripts.
- Added PV02 motion profiles while retaining support for PV01 files. Added synthetic motion, timing, flicker and UI checks.

## 0.1.5 · 28 December 2026

- Added Eco colour estimation for stationary video overlays and stills with sufficient background variation. Added a known-colour fallback, editable RGB values, automatic peak opacity, per-pixel coverage and a confidence overlay.
- Added optional noise rejection during estimation. Analysis uses cropped FFmpeg samples and streaming Rust statistics. Preview and export share RGB-aware inverse blending and round the result to the closest 8-bit value.
- Added scan progress, cancellation between samples and undo for applied estimates. Kept the earlier white/black video shape learner.
- Added portable .pvoid profiles, a browser filter, resolution and mask-size validation, and undoable profile loading. Profiles include all regions.
- Added tests for varied and flat backgrounds, RGB recovery, opacity levels, compressed exports, profile round trips, malformed data and undo. No new runtime dependencies.

## 0.1.4 · 28 December 2026

- Added independent restoration methods, colours, opacity and feathering. Prevented double correction when region settings conflict.
- Added a brush mode to extend the active region, with per-stroke undo.
- Added synchronized side-by-side comparison, fullscreen, previous/next source timestamps and an optional clickable filmstrip.
- Added Windows preview audio with volume and mute. FFmpeg supplies stereo PCM to a locally bundled Windows build of TinyAudio. Export audio settings are unchanged.
- Limited Fill to the selected bounding rectangle and one pixel of surrounding context. Composited the result back onto the source.
- Added tests for mixed corrections, overlap rejection, brush joining, variable frame intervals, playback audio decoding and timeline samples.

## 0.1.3 · 28 December 2026

- Added additive boxes, brush strokes, polygons, active-region erasing, movement, corner resizing, cycling and deletion.
- Added one-pixel mask dilation and erosion, edge feathering, selection tint, full-size PNG mask exchange, keyboard shortcuts and bounded undo/redo.
- Added wheel zoom, middle-drag pan, fit reset, draggable original/restored wipe, hold O in Compare, and four muted review speeds.
- Merged overlapping regions before correction. Disjoint regions retain separate crops. Added mask-aware Fill and shared preview/export processing.
- Fixed stale learning results after editing the selection or changing colour. Changed playback sampling to a 15 fps filter before restoration to avoid excess output frames.
- Added synthetic mask, video, comparison, edit-history and offscreen rendering tests.

## 0.1.2 · incoming baseline

Grid/list browser, background thumbnails, sorting, filtering, pagination, clip range selection, inline preview, rectangular Fill and Unblend, experimental mask learning and export.
