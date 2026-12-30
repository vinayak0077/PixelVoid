# PixelVoid 0.2.47 · Windows x64

## Windows keyboard editor

Press **F9** with PixelVoid in the foreground. The keyboard editor uses Windows controls for its status, command list and text fields. Tab moves between controls. Arrow keys select a command. Enter runs it when the list has focus. Escape returns to the app. Reopen F9 after each action to read the updated status. These controls supplement the main interface. Native screen reader behavior still needs confirmation.

1. Use Alt+F to enter an absolute file path and Alt+O to open it. Wait for loading to finish.
2. Press F9 again. Enter X and Y from the top-left corner in source pixels, starting at zero. Enter positive width and height, then Alt+A to add the rectangle. Alt+M moves the active selection with its dimensions unchanged. Moving an aligned selection can clear its alignment. Undo uses the normal editor history.
3. Select a region and use F9 to choose Fill, Unblend or LaMa. The model prompt also has F9 actions. Save and load profiles through the command list. A file picker accepts an absolute path through F9.
4. Press F8 to open export. Once encoders are ready, press F9 and enter a destination folder and optional file name. Choose **Export a copy** and run it. During export, F9 displays a progress snapshot and offers pause or cancellation. In the queue, F9 accepts additional file paths when a recipe is active and exposes queue controls. In settings it offers common AI preferences and model actions.

## Learned video blending (experimental)

Choose a LaMa video region, then **Motion → Learned blend**. Turning this on enables AI smoothing. Turning learned blending off keeps fixed smoothing enabled. Disable AI smoothing to work frame by frame. Preview remains a single frame.

For eligible pixels, a small CPU network estimates the contribution of three aligned raw repairs using RGB differences at the centre and four neighbours. The current frame always contributes at least 30%. Mask edges and missing history use the regular smoothing rules. The included parameters were trained on synthetic patches with drift, noise, blur and misalignment. Training requires NumPy only if regenerating the parameters. The app needs no Python installation. This is a learned fusion step after framewise LaMa. It has not been validated on real footage.

Before LaMa fills an unfeathered mask, the exporter can also recover background revealed in the next frame. This requires a single model crop per region, consecutive samples at most 100 ms apart and an RGB frame of at most 32 MiB. The future crops share 4 MiB. Nearby regions are excluded from background transfer. If both source frames have visible but conflicting samples, LaMa fills the hole. Protected intervals, incompatible poses and uncertain matches limit transfer. Moving foregrounds can still cause ghosting.

Profiles using learned blending require PixelVoid 0.2.32 or newer (PV13). Saving with this option disabled retains earlier formats. AI weights for LaMa and FFmpeg remain separate.

## Keyboard commands and window controls

Press F1 in the editor to find commands. Type part of an action name, use Up or Down to select a result and Enter to run it. Escape closes the menu. Opening it pauses playback. The list varies with the media and selection. Finish active work or close other panels before opening it.

F10 in the windowed editor toggles a custom title bar for this session. Drag the filename area to move the window. Right-click that area or click PixelVoid for the system menu. Use Native bar to restore the standard Windows controls and native edge resizing. F11 remains fullscreen. Restarting always restores native window controls.

## Install or run portable

Use the portable ZIP to keep your existing folder, or run the unsigned per-user setup. Setup installs in %LOCALAPPDATA%\Programs\PixelVoid, adds a Start menu entry and offers a desktop shortcut. Close the app first. Put your existing ffmpeg.exe in that folder or keep it on PATH. Models and FFmpeg are separate. Uninstall through Windows Settings. Uninstall removes the packaged files and leaves your settings, models, reports and added media in place.

## Cover a drop shadow

Select Fill or LaMa. Draw a tight mask around the mark. Before tracking, choose Detect shadow / outline to scan the current source frame. PixelVoid looks up to six pixels beyond the mask for connected dark or light fringes against a stable background. It needs ten pixels of context in the search direction. Inspect the added pixels, especially on detailed footage. Undo with Ctrl+Z. The updated mask applies across the clip until you edit or track it. It cannot identify every shadow and may include nearby scene edges.

For manual correction, use the diagonal arrows to extend the selected pixels toward the shadow in 2 px steps. The mask retains the original coverage and clips to the image. Check the overlay and undo any overshoot. This changes the mask and can cover small holes. Do this before tracking. Reshaping disables temporal smoothing on that mask. Complex backgrounds and overlapping marks still need review.

## Build the optional installer

After Build.cmd produces dist, use NSIS 3 with packaging/setup.nsi. Keep dist clean of personal data and unrelated files. FFmpeg is distributed separately. The Start menu shortcut uses PixelVoid-Desktop.ico beside the executable. To repair a manually created shortcut, open its Properties, choose Change Icon and select that file. MSVC builds without rc.exe on PATH link packaging/PixelVoid.res. Regenerate this fallback after changing the icon or dialogs with rc.exe /fo packaging\PixelVoid.res packaging\icon.rc from a Developer Command Prompt.

## Install the update

Close PixelVoid. Extract the whole update together, including Checks, notices and the checksum manifest. Keep your existing ffmpeg.exe. Launch PixelVoid.exe. The supplied update is unsigned. A publisher can sign a separate build using the source instructions below. No Rust installation is needed.

If AI reports that the runtime failed to load, first check that both DLLs came from this update. Microsoft ONNX Runtime also needs the x64 Visual C++ runtime on Windows. If it is missing, use the [Microsoft x64 redistributable](https://aka.ms/vc14/vc_redist.x64.exe) and restart PixelVoid. Other tools work without the ONNX Runtime files.

## Find and retry batch jobs

Search by filename or source folder. Combine the search with Waiting, Running, Attention or Saved. Attention includes failed and interrupted jobs. The count covers all matching pages. Clear the search before moving jobs up or down.

When the queue is idle, Requeue failed returns matching failures across all pages to Waiting. Review interrupted or cancelled jobs individually. Start all waiting runs all waiting jobs, including those hidden by filters. Clear all saved removes completed entries across the queue and keeps the exported files.

## Monitor export speed

During export, 2× means the renderer processes two seconds of output per second of active encoding. The display uses the duration of the sample or trimmed selection. Each running batch item has its own timer. Active time excludes confirmed pauses and starts with the encoder. Preparation and finalization may take additional time.

The remaining time blends recent progress with the preceding rate. When no new progress arrives for five seconds after an initial speed reading, the estimate gives way to a waiting message. Slow AI frames can cause this. The estimate returns when progress resumes.

## Test an export and estimate its size

Move the playhead to a representative scene, open F8 and choose 3 seconds or 10 seconds under Test export. The sample starts at the playhead when possible. It moves earlier to stay within the trim and shortens if necessary. PixelVoid saves a separate PixelVoid-Sample MP4 in the output folder. Keep it for review or delete it when finished. Start export still uses the original name and full selected range.

The estimate scales the sample file size by the ratio of selected duration to requested sample duration. It includes audio and file overhead. Short samples, scene changes, variable frame rates and different audio settings can affect accuracy. Audio copy uses AAC in the sample because it is trimmed. Try a second scene if quality or motion varies. Changing encoding settings clears the old estimate.

## Quick video setup

Open F8. Compact uses CPU H.264 at CRF 24 with a 1280-pixel long-edge limit. High quality uses CPU H.264 at source dimensions and CRF 17. Master selects lossless RGB at source dimensions. These presets keep the current audio selection and use source timing, or 24 fps for LaMa. Buttons depend on installed encoders.

Reuse last copies the latest direct video export settings from this session. It keeps the current filename, destination and metadata preference. Trimmed clips switch copied audio to AAC. Encoder discovery is cached for the session. Restart PixelVoid after replacing FFmpeg.

To aim for a video size, enter decimal MB in Video MB and press Enter or Set bitrate. The calculation uses the current trim length and switches to bitrate control. The size is approximate. Audio, metadata and container overhead add bytes. Use a smaller target for strict upload limits. This control is unavailable for lossless video.

## Preserve repaired pixels on export

Open F8 and select **RGB lossless** under Codec. The option appears when FFmpeg includes libx264rgb. Keep source size and frame rate for a master copy. This CPU mode writes lossless 8-bit RGB H.264 to MP4. It skips chroma subsampling and lossy compression after the filters. It cannot recover detail already lost in the input. Scaling, frame-rate changes, color conversion and the repair itself still affect output. Audio has separate settings.

Allow much more disk space. Some players and hardware decoders cannot display these files. Keep the usual H.264 setting for sharing. Finish any RGB lossless queue items before opening an older PixelVoid version.

The update also includes Run-Release-Check.cmd and a short sync clip for optional Windows validation.

## Local hardware report

Close the editor. In a writable extracted folder, open PowerShell and run `.\Check-Windows.cmd --report`. The app creates a numbered PixelVoid-Diagnostics text file. It probes FFmpeg encoders and inference providers, checks the installed model and tries two generated repairs per available backend. With no model it skips full inference. Allow several minutes. The process peak can include earlier checks. It does not measure dedicated GPU memory. Review each entry for errors. The report stays local and may include paths in error messages.

## Timeline and temporal repairs

Dragging the playhead now uses double precision with a millisecond step. Use frame stepping to select individual source timestamps when they are closer than the display can show. Equal timestamps share one navigable time. With AI smoothing enabled, PixelVoid searches for motion up to 24 pixels per axis on a 16-pixel grid inside the repair. Matching in both directions and agreement between nearby grid points help estimate motion in less distinctive patches. Each proposed displacement must improve the local match and stay inside the hard mask. With learned blending, up to 128 anchors can search 64 pixels per axis. Matching vectors on opposite sides can guide missing cells when the mask stays connected. A two- or four-pixel search handles remaining detail.

## Verify the extracted update

Run **Verify-Windows.cmd** from the extracted update to compare its files with SHA256SUMS.txt using Windows PowerShell. This detects corruption or incomplete extraction. The manifest is included in the same unsigned archive and cannot authenticate its publisher. FFmpeg, downloaded weights and user data are outside the manifest. The application checks both runtime DLLs again before enabling inference.

## Test AI acceleration

Open **Settings → AI models → Test CPU and DirectML**. This runs a tiny built-in ReLU calculation with known answers. It needs both supplied DLLs and no LaMa download. CPU is tested first. On Windows, the second test requires a DirectML session with CPU fallback disabled. It does not change your settings. If only CPU passes, leave Try DirectML off. A successful test covers this operation, not every LaMa operator. Actual LaMa sessions keep CPU fallback enabled.

## Full model benchmark

Install the optional model, then open **Settings → AI models**. Choose **Benchmark CPU** or **Benchmark DirectML**. Each test unloads the retained editor session, verifies the model, and repairs the same synthetic mark twice. No personal files or network access are used. Stop cancels the test at the next cancellation point. A failed DirectML setup does not get reported as a GPU result. A DirectML session can still contain CPU operations.

Setup includes verification and session creation. First and warm times include the repair, with caching disabled. MAE is the mean absolute channel error inside the synthetic mark on a 0–255 scale. Pixels outside the mask must stay unchanged. The peak reading covers the current application process since launch, including earlier edits. It excludes GPU memory and child processes. Restart before comparing machines. The test uses no FFmpeg child processes.

## Video smoothing and reuse

Select a LaMa region on a video and enable **Motion → AI smoothing**. For unfeathered, single-crop masks, PixelVoid searches up to 16 pixels per axis (48 with learned blending) for corresponding background detail between consecutive frames. When enough patches agree on the translation, previously visible source pixels outside the old box can fill parts of the new mask before LaMa processes the rest. Use a mask covering the entire mark. Parallax, moving objects and repeated textures can introduce incorrect details. Turn AI smoothing off for independent frame repairs.

After inference, similar repaired pixels can draw 25% from the preceding raw repair and another 12.5% from the one before it when available. Pose changes, protected intervals, long gaps and large differences restrict reuse. Partially covered pixels are excluded. Preview shows only a single frame. The model itself still runs on one image at a time.

The export can reuse a repair when the region, pose and all the model's input pixels remain identical, even if the rest of the frame changes. The local cache is limited to 12 MiB of retained pixel data across regions. Smoothing is skipped above 1,048,576 pixels per transformed box or when no prior entry fits. Tiled and reduced crops require fresh inference unless the whole-frame repeat path applies. Fast action, textured backgrounds, rapid cuts and low-contrast occlusions can still flicker. Inspect a short export at normal speed.

## Keyboard review

F2 shows Original, F3 opens Preview, F4 opens Compare, F6 toggles the inspector and F8 opens export settings without starting a job. These shortcuts apply in the editor. Alt+F4 remains available to Windows.

## Tracking a rotating or growing object

1. On a clear frame, select the object and a small margin of detail. Choose **LaMa** for the selected region. Use **Original** to return to the source.
2. Open **Motion → Track rotation + scale**. This optional video mode estimates position, uniform zoom and clockwise rotation against the first sampled frame. Ordinary **Track forward** keeps the original mask size and resets the pose track. Use that for simple movement.
3. Review the outline and the angle and scale readout. Check the repair with **Compare**. Mark hidden intervals as skips. Clear the track before reshaping the mask. Undo restores the previous track.
4. Use a short export first. The supported range is 70–130% and −90° to +90°. The search changes by up to five percentage points and five degrees every 100 ms. Include at least 12 × 12 pixels at the tracking resolution, which has a maximum long side of 960 pixels. Rapid turns, patterns with repeating detail, overlapping subjects and long occlusions can cause drift or stop the track.

## Playback quality

Open **Settings → Performance**. Select a playback rate and longest side, then save. The defaults remain 15 fps and 1280 pixels when opening settings from earlier versions.

- Use 24 or 30 fps to review motion more closely. For a slower machine, start at 15 fps and 720 pixels.
- The 720, 1280 and 1920 pixel limits apply separately to each view in Compare. Smaller sources keep their native size. Lower settings reduce the amount of image data sent to the player. Timed repairs can still require full-resolution processing.
- The audio monitor follows the selected rate and playback speed. Actual playback can fall behind on slower hardware. Paused frames retain source resolution. Use comma and period for exact steps.
- Playback settings leave the export rate, AI frame-by-frame preview and tracking scan rate unchanged.

## Playback and precision

- The slider occupies a separate row so the frame controls remain usable at smaller window widths. Losing focus pauses playback, releases a held original preview and drops unfinished drags. Polygon vertices remain available when you return. Press Space to resume.
- While playing, use **Reconnect audio** after changing the default output device or **Retry audio** after a device failure. This restarts playback at the current frame and enables sound. Audio monitoring follows playback speed.
- Use comma and period to step by source timestamp, then set the export start and end. Direct export retains the precise step times. For source-rate H.264 and HEVC software exports, use a recent FFmpeg with filter time base support and the setts bitstream filter. Trimmed exports in these modes disable B-frames to keep the last packet within the requested range. The slider is for approximate navigation. The saved batch queue and motion keys use milliseconds. Playback defaults to 15 fps. Frames with identical timestamps share a step.
- On Windows, test at your display scale, use F11 twice, switch to another window mid-polygon, then return and finish the shape. Play at half speed, change the audio output and reconnect. Run Check-Windows.cmd for the included offline tests.

## Tiled LaMa restoration

Large sparse masks and narrow strips can use several overlapping native-scale passes. PixelVoid reads every tile from the same input, includes neighboring holes in the model mask and blends predictions before compositing. Empty tiles are skipped. A large solid object needs more context, so dense masks and grids beyond 12 tiles or two million selection pixels use a single scaled pass. The per-region mask limit remains 16 megapixels. Crops reduced to model size use area averaging and forward projection of thin mask strokes.

## LaMa video · experimental

1. Open an SDR clip and select an object. For movement, choose **Motion → Track forward** on the original, then inspect the path. Add position keys as needed. Mark occlusions as skips. The active interval and skips apply to each region independently.
2. Choose **LaMa**. Install the optional model when prompted. **Preview** and **Compare** process a single frame. Use comma and period for frame stepping. Play the original for real-time navigation. The restored video becomes playable after export.
3. Set start and end for a short trial. Choose **Export**. The default is 24 fps if the saved preference was Source. Choose **Source** explicitly to preserve variable timestamps for CPU H.264, H.265 or RGB lossless. Source timing holds one extra RGB frame of up to 32 MiB and requires increasing timestamps. Select a fixed rate for larger frames, AV1, hardware encoders or incompatible FFmpeg builds. Fixed rates can drop or repeat frames. Use AAC or mute for a trimmed clip.
4. Keep FFmpeg beside the app. The encoder reads original audio separately. Changed frames can require multiple AI runs. Start with a fraction of a second on CPU. Exact repeats at up to 2,097,152 pixels can reuse the prior output when the active regions and positions match. Pause and cancel are available during export.
5. Save a profile to reuse video masks, path keys and skips on matching footage. Angles beyond ±45° use PV12 and require 0.2.22 or later. Smaller rotations and scale keep PV11 compatibility with 0.2.19. Without learned blending or pose keys, LaMa video profiles use PV10. Still-image AI profiles remain PV03.

This mode applies the still-image model to individual frames. Detail may vary between frames, especially around scene cuts or moving textures. Use pose tracking to follow rotation or scale changes with LaMa. LaMa ignores Unblend opacity keys. Turn off Clean frame before switching that region to LaMa. No additional weights or online processing are required once the pinned model is installed.

## Keyboard controls

Tab and Shift+Tab cycle through text inputs. Select a video region and press Ctrl+M to toggle Motion. In Unblend with Motion open, Ctrl+Left and Ctrl+Right jump between opacity keys. When paused, Ctrl+Up and Ctrl+Down create or adjust a key at the playhead by one percentage point of peak opacity. Undo works on each change.

## Windows checks and larger masks

The optional **Check-Windows.cmd** in the extracted update runs the bundled test executable in Checks. It exercises the offscreen editor at multiple scaling factors, mask pooling through 8K, timing, cached frame stepping, tracking eligibility and graph controls. Run it from the extracted folder. Neither file is needed to run PixelVoid. A passing result does not verify live audio, device switching, physical pointer alignment or graphics drivers.

Only the teal mask display copy is reduced for large masks. Each RGBA overlay is capped at 8 MiB before renderer overhead. A reduced pixel keeps the strongest alpha in its block so thin strokes can look thicker. The mask used for repair, profiles and export stays at its original resolution. Use Compare to judge fine edges.

## Clean frames and camera alignment

1. Select the unwanted object. Set **Motion → In** and **Out** to limit the edit to one shot. Track the object or add position keys if it moves.
2. Pause where the background under the entire path is unobstructed. This moment may be outside the export clip. Select **Motion → Use current as clean frame**.
3. For a pan, choose **Align background**. Use a range of 0.2 to 48 seconds. Pick a clean frame close to In with distinctive detail around the entire selection. The camera and mark can move independently. For a fixed camera you can skip alignment.
4. For a gradual zoom or camera roll, choose **Align zoom and rotation** instead. If already aligned, choose **Clear alignment** first. Start near the clean frame. Keep a textured border visible on all sides. This option resamples a padded patch and requires the FFmpeg geq filter. Allow extra processing time on large selections.
5. For a camera turning toward or away from a flat surface, choose **Align perspective**. Start with a short shot of a textured wall, sign or tabletop. Keep the entire selection on one surface. Leave visible detail around all four sides and space for the crop to grow. The selection must be at least 12 × 12 pixels in the reduced review stream. This option also uses FFmpeg geq.
6. Seek back to the mark and use **Compare**. Adjust feathering to blend the edges. Clear the reference in Motion to return to ordinary Fill. Undo and redo also work.
7. Save the profile to reuse the timing. PV04 stores the timestamp in milliseconds. PV05 adds the aligned source path. PV06 saves zoom and rotation. PV07 saves perspective. Every batch item samples its own video at that time and reuses the same path. Use aligned profiles only on clips with matching motion. Older profiles still load.

Alignment starts at In. The first search covers up to 32 review pixels per axis. Pan mode searches 12 pixels per 0.1 second after that. Each advanced mode refines the previous estimate at each sample. The review stream has a maximum long edge of 960 pixels. A weak match, a frame edge or a likely cut may shorten Out. Check the final frames in Compare. Undo restores the previous range. **Clear alignment** keeps the clean frame and current range. Moving the selection, editing position keys or changing In or Out clears alignment. Align again after edits.

Without alignment, the source uses matching screen coordinates. Zoom and rotation alignment follows local background motion. Your selection retains its original shape and size. Fast movement, multiple depths, curved surfaces, repeated textures, illumination changes and moving background detail can cause a visible patch or an early stop. Allow up to 16 megapixels for the rectangle enclosing each region's path. PixelVoid temporarily writes that crop as an uncompressed PPM in the system temp directory for each render. A crash can leave temporary files behind.

## Optional DirectML for still images

CPU is the default. In **Settings → AI models**, enable **Try DirectML** and save. Run LaMa, then reopen AI models to see the last session type. This experimental option uses the Windows system DirectML library when available. It retries on CPU after provider setup or inference errors. A DirectML session can still run some operations on CPU. Performance depends on the driver, system library and model. Disable it if unstable. No extra model download is needed to switch providers.

## LaMa image restoration

1. Open a still image. Use Box, Brush or Polygon to cover an unwanted object and its edges. Keep the mask close to the object. Leave some unselected background for context.
2. Click **LaMa** under Method in the inspector. On first use, choose **Download and continue**, **Use Fill** or **Cancel**. If you already have the file installed from 0.1.9 it will work without another download. For offline import, use Settings → AI models.
3. Wait for the preview. **Stop LaMa** returns to the original. **Compare** runs a fresh comparison. If the object leaves a visible trace, extend the mask over the remaining edges and try again. For a clean outline, start with zero feather.
4. Export a PNG or choose Batch for matching still images. Original-size PNG preserves decoded RGB pixels outside the selected mask for LaMa alone. Scaling changes all output pixels. AI output is a prediction and can invent texture or miss fine detail.

A profile can use LaMa on one region and Unblend or Fill on another. Standard regions run first. LaMa regions run sequentially in selection order and can see earlier corrections. Avoid overlapping methods. Brush coverage and feathering limit the composited result to the original selection. Still AI profiles use PV03 and need this version or later. Older profiles still load.

Inference uses local context around each region. Selections beyond the tile budget are scaled to fit the model and may lose detail. Crop masks are limited to 16 megapixels each. CPU inference may take substantial time and memory. Batch AI calls run one at a time. **Keep in memory** in Settings → AI models retains a session between operations. It defaults to off. Save the setting to apply it. The runtime library can remain loaded after the model session is released.

## Settings

Open **Settings** in the top bar. **Save** applies the selected defaults and stores them in %LOCALAPPDATA%\PixelVoid\settings.json. **Back** discards unsaved preferences. **Reset defaults** prepares the original settings for review. Save to commit. Resetting preferences leaves files, models and queue history intact.

- **General** sets inspector visibility, initial browser layout and sorting, Eco noise guard, brush radius, selection tint, preview volume and mute.
- **Performance** sets a thumbnail cache target and FFmpeg complex filter thread count per process. Neither is a total RAM or CPU cap. The defaults remain 48 entries and two filter threads.
- **Export defaults** selects preferred codec, quality, frame rate, audio and metadata settings. Saved batch jobs keep their own options.
- **Hardware** shows processor information, RAM and free space on the model drive in Windows. Test H.264 encoders runs a short FFmpeg check on demand. A pass does not establish AI or other codec support.
- **Shortcuts** remaps six tool keys. Type a letter to assign it. Reusing a letter swaps the two actions. O remains reserved for viewing the original.

### Optional model storage

**AI models** manages one LaMa FP32 file at a time. You can skip the download and use all existing restoration tools offline.

1. Keep the default model storage or paste an absolute folder and save. PixelVoid uses a PixelVoid-LaMa subfolder. Changing the location leaves previous files in place.
2. Open AI models to check the local file. **Download** fetches the pinned weights from Hugging Face over HTTPS using Windows system curl.exe. No media is uploaded. Pause preserves the partial file. Resume requires HTTP range support. A complete file is checked locally before installation.
3. For offline import, drop the matching file on this tab or paste its full path and click **Import and verify**. The original stays in place. Allow at least 208 MB free for staging in addition to any installed copy.
4. **Verify** checks file size and SHA-256. **Update / repair** installs the 512 × 512 version, replacing the managed copy only after successful verification. **Remove** requires confirmation and deletes the managed model and partial transfer in the selected folder.

The [publisher](https://huggingface.co/Carve/LaMa-ONNX) lists Apache 2.0. Both known files are 208,044,816 bytes. PixelVoid verifies their SHA-256 hashes and uses the input shape reported by ONNX Runtime.

- [Default 512 × 512](https://huggingface.co/Carve/LaMa-ONNX/blob/c3c0c9e468934d62e79c329e35d82dd09ff8c444/lama_fp32.onnx) uses 1faef5301d78db7dda502fe59966957ec4b79dd64e16f03ed96913c7a4eb68d6.
- [Legacy 1024 × 1024](https://huggingface.co/Carve/LaMa-ONNX/blob/e275878a20617ecfa82efabe446be19411685500/lama_fp32.onnx) uses 4b187e02a5e1eeab97a21ae39a3e780bc9943d64dd90dbaa9ffd73da12da52f0.

The Windows packages include [Microsoft ONNX Runtime 1.22.0 with DirectML support](https://www.nuget.org/packages/Microsoft.ML.OnnxRuntime.DirectML/1.22.0), its notices and the Rust ort licence. PixelVoid disables ONNX Runtime telemetry at initialization. Model weights are excluded. Existing 0.1.9 partial downloads cannot resume against the new file. Start a fresh download or import a verified file.

## 0.1.8 · Batch processing

1. Open one representative file. Make a selection or load a .pvoid profile, then check the result in Compare. Choose **Export settings**, select the output folder and encoding options, then click **Batch**. This queues the open file and captures the current regions, masks, motion, clip range and settings. Batch always uses numbered names based on each source filename.
2. Drop several files onto the queue or choose **Add files**. Click individual files or search and use **Add all matches** throughout the current folder. Subfolders are excluded. Choose **Done**. Check the list before starting, especially when the source folder already contains exported copies.
3. Use **Up** and **Down** to reorder waiting files. Choose one to three parallel jobs and click **Start queue**. One is the default and a good starting point for large videos. Each additional worker can use substantial CPU and memory. Reducing the limit lets existing jobs finish.
4. **Cancel** stops one file. **Finish active** lets current jobs finish and keeps the rest waiting. **Stop** cancels active exports and leaves waiting files alone. **Retry** returns a failed job to the waiting list. Click **Start queue** if the queue is idle. **Remove** and **Clear saved** only remove records and unused queue profiles. Output files stay on disk.
5. Choose **Back** while idle to return to editing. Each new batch captures its own settings. Use **Queue** in the top bar to revisit jobs and history, including after restarting. Interrupted jobs show **Review**. Check any existing output before retrying. Recovery restarts the selected file from the beginning. No jobs run automatically on launch.

Use matching source dimensions and marks in the same positions. Timed profiles and clip ranges need compatible video durations. Use a full-range static profile to mix images and videos. A mismatch fails that job individually. The queue stores at most 256 entries including history, with 16 per page. Progress counts files equally, including failed attempts as finished attempts.

Queue state is local to this Windows user in %LOCALAPPDATA%\PixelVoid\Queue. It includes source and destination paths, error messages, settings and profile snapshots. Keep original files in place. One window can manage the queue at a time. Forced shutdown may leave unfinished staging folders or an unused profile. Transfer the source ZIP separately from personal queue state.

## 0.1.7 · Export

1. Select the areas to restore. For video, set the clip range in the inspector if desired. Choose **Export copy**, **Export clip** or **Export settings**.
2. Keep the source folder, paste a folder path or choose **Browse** and **Use this folder**. Leave the filename blank for an automatic numbered copy. A custom name must be unused. The app supplies .png for images and .mp4 for video.
3. Choose **Original** or a smaller longest side. Restoration happens at source resolution before resizing. Smaller sizes use Lanczos sampling and even dimensions. **Source** keeps video timing, including variable frame intervals. Fixed frame rates duplicate or drop frames.
4. The panel lists encoders included in your FFmpeg build. CPU choices use libx264, libx265 and libaom-av1. For a first test use H.264, CPU and CRF 17. Move Quality right for higher quality and lower CRF. Bitrate mode targets 100 to 100,000 kb/s. The video size estimate excludes sound and container overhead. AV1 software encoding can be slow.
5. NVIDIA NVENC, Intel Quick Sync and AMD AMF use bitrate mode and require a compatible device and driver. Their presence in FFmpeg does not establish device compatibility. If export fails, try CPU. Only encoding uses this hardware setting.
6. Choose AAC, Mute or Copy. Copy preserves compatible full-length audio streams. If the input audio cannot be muxed into MP4, choose AAC. Trimmed clips support AAC or Mute. Keep uses FFmpeg's default metadata handling. Strip disables automatic source tag and chapter copying. Encoder and format fields can still appear.
7. Click **Start export**. Time and total size estimates appear when progress and byte counts are available. They can fluctuate or be absent on short jobs. Pause and Resume apply to the current video encoder session. Cancel discards the unfinished export. Closing PixelVoid during export requests cancellation. Wait for Saved before exiting to keep the file.

Reopening the export panel restores your saved defaults. Use an existing writable directory. On drives without hard links, allow room for two output files during the final copy. A forced shutdown may leave a temporary .pixelvoid-* folder.

## 0.1.6 · Moving video regions

1. Pause on a clear frame, select a region and expand **Motion** in the inspector. Finish shaping it first. For a temporary Learn logo shape mask, save and reload a profile before tracking.
2. Choose **Track forward** to estimate a path. Include distinctive edges inside the selection. This replaces later keys for that region. The first scan starts the region at the playhead. A likely cut, weak match or tracking limit can shorten the active range. Scrub through Compare to check the result. Undo restores the previous path.
3. For manual animation press **K** or **Add key**, seek, then drag with Move or nudge with the arrows. After the first key, moving a region adds or corrects a key at that time. Positions interpolate in a straight line and hold outside the keys. **Prev** and **Next** jump between keys. **Clear keys** freezes the current position and unlocks shape edits.
4. Set **In** and **Out** at the playhead to apply the region from In up to but excluding Out. These times stay relative to the original video when exporting a clip. **Full range** clears both limits. To extend a scan, restore Full range, set In again if needed, seek to the last reliable key and track again.
5. Optional **Flicker reduction** uses FFmpeg atadenoise over five frames inside the region. Fill supports feathering and masks. Unblend requires a plain unfeathered box. Clean frames use a fixed source and have no smoothing option. Check moving detail for softening. Compare playback or an exported clip to judge the effect. A paused frame has limited temporal context.

### Skipping a passing object

If a person or object hides a tracked mark, **Track forward** keeps the original template. Normally it searches locally for up to 0.7 seconds and needs two consistent matches. After four steady 100 ms movements it can search for up to 3.3 seconds including confirmation. From 0.7 seconds it requires three consistent matches, rising to five at 1.7 seconds. The prediction is bounded to 160 review pixels per axis for steady motion and 48 otherwise. The skipped range runs from the first uncertain sample up to the first confirmed position. A cut, a timeout or a second equally plausible mark can end the track at the first uncertain sample.

Open **Motion** and select a skipped range to jump to its start. Seek to a new boundary and choose **Set skip start** or **Set skip end**. The end time is the first frame eligible for repair. **Skip next 0.1 s** creates a range at the playhead. Touching ranges merge. **Restore** removes that skip and allows repair within In and Out. Undo reverses an edit. Position keys and background alignment stay separate. Retracking keeps existing skips, so remove unwanted ranges manually.

Review both edges in Compare. The scan samples every 100 ms and can miss shorter events, partial obstructions or convincing lookalikes. Expand a skip to cover any affected frames. During a skip this region contributes no repair. Export encoding can still change pixels. Use at most 32 separate ranges per region. Profiles with skips require PixelVoid 0.2.5 (PV08). Older profiles still load.

Tracking handles translation with a fixed shape. It samples at 10 Hz, up to 960 pixels on the long edge. The selection must cover at least 6 × 6 review pixels. Normal search extends 20 review pixels per axis. If that fails on a distinctive, unrotated template, PixelVoid can search 72 pixels per axis and requires a second consistent observation before accepting the jump. After four steady movements the search also covers the predicted next position for faster motion, while retaining the old center. Recovery searches within 24 pixels of a predicted location. Rapid motion, similar patterns, transparency, changes in size and camera flashes can cause drift or early stops. Each pass covers up to 48 seconds with 512 keys total per region. Keep simultaneous paths apart. Potential collisions can block processing even if the shapes barely miss. Save a profile to retain keys and ranges. Timed profiles need 0.1.6 or later.

## Edit skipped intervals

In **Motion** for Fill or Unblend, use the bar labeled **Skipped intervals**. Amber sections leave the source untouched for the selected region. Overlapping regions still apply their own repairs.

- Left-drag across the bar to skip an interval. Touching and overlapping skips merge.
- Right-drag across an amber section to restore repair for that interval. Cut a hole in the middle or restore across several skips in one gesture.
- Drag in either direction. The label shows both times in seconds. Release to apply, or press Esc during the drag to cancel. Each change takes one Undo. A click alone leaves the edit unchanged.
- Use Zoom + and the lower overview strip for narrow sections. Edits stay inside the visible window. For exact source frame boundaries, step through the video and use Set skip start or Set skip end.
- A region holds up to 32 skips. If a split or addition would exceed the limit, the original intervals stay intact.

## Review and adjust opacity

Open **Unblend → Motion** on a video region. Add an opacity key with a percentage button or run a fade scan. The graph appears when the region has opacity keys or skipped intervals. With skips alone, the line stays at peak strength outside skips.

- The graph initially covers In to Out. The times above it show the visible interval. The teal curve shows 0% of peak at the bottom and 100% at the top. The white line marks the playhead. Amber bands mark skipped time where the repair is disabled regardless of the curve.
- Use **Zoom +** to halve the visible duration around the playhead down to 100 ms, or the whole region if shorter. **−** doubles the window around its midpoint. **Fit** shows the whole region. **Center** locates the playhead at the current scale.
- The overview strip below the skip bar always shows the whole region. Click the strip to move the teal window without seeking or editing. Previous, Next and skip jumps bring off-screen targets into view. Zoom and pan are local to the editor and do not enter undo history.
- Hover to read source time and opacity. Click the graph to seek or click a dot to jump to that key. Use Previous and Next for tightly spaced dots.
- Left-drag a dot vertically to change its opacity at the same timestamp.
- Right-drag a dot horizontally to change its time at the same opacity. Gray marks the old position and teal tracks the new one. The key snaps within five graph pixels of the playhead when reachable. Zoom in for finer control.
- Timing stays within the visible window and at least one millisecond from adjacent keys. Time is stored in milliseconds, so the dot can fall between video frames. For a frame-aligned edit, step to the frame first and snap to the playhead.
- Both gestures preview the curve locally. Release to commit one undoable edit or press Esc during the drag to cancel. The playhead, position keys and skips stay fixed. A key inside a skip still affects the surrounding curve, but repair remains disabled within that skip.
- Very short skips are drawn at least two pixels wide for visibility. Use the skip list for precise boundaries.

## Mixed fades and sudden changes

Use **Unblend → Motion → Detect mixed changes** when a mark fades in, cuts out and returns at a different opacity. The scan checks each source frame and follows the current position path.

1. Select the mark, set its colour and peak opacity, and check the mask on a visible frame. Leave two clean pixels around the box throughout the shot.
2. Set **In** and **Out** to cover 0.5 to 48 seconds, up to 3,000 source frames. The scan is available when the region has no opacity keys. Use **Clear fades** only if you intend to replace existing keys.
3. Choose **Detect mixed changes**. The scan adds editable skips where the mark disappears and opacity keys for each visible stretch. Existing skips stay protected. If the mark only switches between hidden and full strength, the scan can return skips alone.
4. Check **Compare** on both sides of each transition. Adjust individual opacity keys or skip boundaries as needed. One **Undo** immediately after scanning restores the previous keys and skips. Saved profiles reuse the existing PV08 or PV09 format.

The scan stops without changing the edit if it encounters an uncertain measurement, an isolated visible frame or too many changes. A region supports up to 32 merged skips and 128 opacity keys. Incorrect peak opacity, weak contrast and textured backgrounds can give misleading results. For gradual changes alone, **Detect fades** is faster because it samples ten frames per second.

## Marks that switch on and off

Choose **Unblend → Motion → Detect on/off** for translucent marks that appear or disappear suddenly. Use **Detect fades** for gradual transitions.

1. Pause on a visible frame. Select the mark tightly and set its colour and full visible opacity. Use a mask for irregular lettering. Keep two clean pixels around the selection throughout the shot.
2. Check the position path if the mark moves. Set **In** and **Out** around 0.5 to 48 seconds of footage, up to 3,000 source frames. The button is available on Unblend regions without opacity keys.
3. Run **Detect on/off**. PixelVoid reads the source frames, preserves existing skips and adds hidden intervals as editable skips. **Cancel scan** discards pending results. If the scan finds uncertain frames, try a tighter mask or a shorter shot.
4. Check the result in **Compare**. Click a range to jump to it, then adjust either edge or choose **Restore** to remove that skip. One **Undo** immediately after scanning restores the previous set. **Save profile** keeps the skips for later edits or batch jobs.

The scan needs clear visible and hidden samples. It rejects ambiguous measurements, isolated single-frame appearances and more than 32 merged ranges. Timestamps use whole milliseconds. For two-colour marks scan each mask separately. The playback preview applies timed repairs, including skips, fades and position keys, before reducing frame rate. On fast or high-resolution footage this may make playback slower. Use frame stepping to inspect short gaps.

## Fading video marks

Use **Unblend** for a translucent mark that gradually appears or disappears. First choose the overlay colour and set the main **Opacity** slider to the mark’s peak opacity. Finish any mask estimation before adding timing.

### Detect fades

1. Select the mark tightly. For lettering or an irregular logo, use a mask that follows the visible shape. Keep a clean two-pixel border around the selection throughout the shot. Set the overlay colour and peak opacity under **Unblend**.
2. Open **Motion**. For moving marks, check the existing position track first. Set **In** and **Out** around one shot lasting 0.5 to 48 seconds. The scan uses the region range, independent of export trim settings.
3. Choose **Detect fades**. The button appears on video Unblend regions without opacity keys. Existing keys are protected. Use **Clear fades** only if you want to replace them. **Cancel scan** leaves the region unchanged.
4. Review in **Compare**. Use the opacity controls to adjust individual keys. One **Undo** reverses the whole scan. For two-colour masks, scan each region separately. You can save the result in an existing PV09-compatible profile.

The scan measures visibility ten times per second using the selected colour, mask and nearby background. It skips protected intervals. It needs a consistent background estimate and a visibility change of at least 20 percentage points relative to peak. Strong texture, incorrect masks, low contrast or a changing overlay colour can cause errors or rejection. Fast cuts and changes shorter than 100 ms may be missed. Use **Detect on/off** or manual skips for abrupt changes. No AI download is required.

### Set or refine keys manually

1. Pause where the mark starts to appear. Open **Motion** and choose **0%** in the opacity section.
2. Seek to the first frame where the mark is fully visible and choose **100%**. The opacity rises linearly between the two keys.
3. For a fade out, add another **100%** key where the fade begins, then a **0%** key where the mark disappears. To fine-tune a frame, use **50%** or the five-point adjustment buttons. Every button sets a key at the playhead.
4. Check the result in **Compare**. **Previous** and **Next** in the opacity section jump between opacity keys. **Remove key** removes the current opacity key. **Clear fades** restores constant opacity without touching position keys. Undo reverses each edit.

Values are percentages of the peak. For example, 50% of a 40% peak gives 20% opacity before mask weighting. The first and last levels hold outside their keys. In, Out and skipped ranges still take priority. A 0% key leaves the region untouched. A single key applies the same level everywhere within the active range.

Set up to 128 opacity keys per region. They follow source time when exporting a clip or running a batch. Fixed two-colour masks can have separate fades. Use **Next** in the region selector to switch masks. Adding a key turns off flicker reduction. Fill and clean-frame repair ignore stored opacity keys. Profiles with fades require PixelVoid 0.2.8 or later. Older profiles still open.

## Two-colour video marks

Use **Detect two colours** for stationary, translucent graphics with two clearly different colours, such as white letters with a dark outline. Both colours must remain in the same place over a changing background.

1. In a video, draw a tight box around the whole mark. Leave two clean pixels outside each edge of the box. Keep motion and timing unset.
2. Select **Unblend** and open **Eco estimation**. Choose **Detect two colours**. The top **Auto detect** button continues to estimate one colour.
3. Check the result in **Compare**. The first region's confidence map covers both masks. Use **Next** to switch to the second region and adjust opacity separately. One **Undo** restores your original selection.
4. Use **Save profile** to reuse both regions. Keep them stationary and unfeathered. Their boxes coincide and their masks select different pixels. Separate opacity keys are supported. Feathering or movement can trigger overlap protection.

This operation needs one spare region slot and space for both masks. A brush or polygon limits the fit. The scan ignores uncertain pixels and rejects poorly separated colours. If it fails, use the single-colour control or draw separate selections. Faint details, overlapping translucent layers, busy backgrounds, changing opacity and compression can leave visible edges. For still images use the single-colour controls below.

## Single-colour Eco restoration

1. Open a still or video. Draw a box around one stationary translucent mark. Leave a clean two-pixel border outside the selection. Use **Unblend**.
2. Click **Auto detect** at the top. The app estimates one RGB colour and a per-pixel opacity mask. It previews the result and records an undo step. For video, the background should change over time. For still images, several background colours should be visible underneath different parts of the mark.
3. If the colour is ambiguous, choose **White**, **Black** or **RGB** in the inspector, adjust the channels if needed and click **Estimate mask**. A single uniform patch on a flat background rarely determines both colour and opacity. The manual opacity slider remains available.
4. Choose **Compare** to inspect the result. **Confidence map** overlays the original with green for stronger agreement and red for weaker agreement. Transparent pixels were excluded. The fit number is a heuristic for retained pixels. It does not measure the percentage of the image restored. Changing the estimate, geometry or settings can clear the map.
5. **Noise guard** is on by default for estimation. It suppresses weak isolated responses and stabilizes similar neighbouring mask values. If very faint lettering disappears from the estimated mask, undo the estimate, turn the guard off and re-estimate. It does not remove compression artifacts from the whole video.
6. **Save profile** stores the current regions, their positions, masks and settings in a numbered .pvoid file beside the input. Open another file of the same pixel dimensions and use **Load profile** or drop the profile onto the editor. It replaces current selections in one undoable step. Original media, playback, export ranges and confidence maps are excluded.

The estimator accepts regions of 16 to 2,000,000 pixels, at least two pixels away from each frame edge. Brush or polygon masks restrict which pixels can be selected. The estimated mask replaces existing mask strengths and resets feathering for that region. Try Undo and a fresh box if repeated estimation misses pixels. Estimation assumes a smooth, locally predictable background and a fixed single-colour mark. Busy textures, opaque pixels, moving logos, fades, shadows and multiple colours can give incorrect results. Use separate regions for distinct marks. Cancel scan stops between samples.

## Quick edit

1. Open or drop a still or video. Pause on the desired frame. Use Original for selection edits.
2. Drag boxes or brush strokes to add regions. Click polygon vertices and press Enter to close. Escape discards an unfinished gesture. By default each stroke creates a region. Click **Brush creates region** to switch to **Brush adds to active** and paint successive strokes into one mask.
3. Choose Move and drag inside a box or drag an active corner. Next cycles regions. Erase affects only the active region. Delete removes it. Clear removes all selections. Grow and Shrink change mask edges by one source pixel.
4. Wheel zooms toward the cursor. Middle-drag pans. Fit resets the view. The zoom percentage is relative to the fitted image.
5. Selection opacity controls only the cyan tint. Feather softens the mask within its crop. Restoration opacity, colour, method and feather apply to the active region. New regions inherit its settings. Still images open in Fill mode. Leave a small clean margin around the mark. For a bright shape on a dark background, PixelVoid may estimate the white overlay opacity and switch the new box to masked Unblend to preserve texture. Manually selecting a method overrides automatic choices for this image. Use Unblend only with a matching colour, opacity and mask.
6. Choose **Remove watermark** (**Remove** in narrow windows) to preview the result. **Original** returns to selection editing. Compare puts the original on the left. Drag across the viewport or move the inspector slider. Hold O in Compare to show the whole original. Play works in Compare. The speed button cycles 0.5x, 1x, 1.5x and 2x. Review starts muted at 15 fps and up to 1280 px on the long edge. Paused seeks use source resolution. The playback clock starts at the first decoded frame and resets after stalls longer than one review frame. Slow processing can still extend playback.
7. Export copy opens the output panel. For a clip, set start and end first.

## Preview controls

- Click **Compare** and then **Show side by side** in the inspector. The two views share playback, zoom and pan. Drag to pan when zoomed. Switch to wipe for the draggable divider.
- Use **F11** for fullscreen and Escape to return. Space plays or pauses video. The comma and period keys seek to the previous and next source timestamps. The < and > buttons do the same. The timeline shows milliseconds and adds hours on longer videos. The first step reads nearby frame times. Subsequent steps within that group reuse the timestamps and decode the selected frame. The search expands up to 120 seconds across sparse frames. If a step finds a frame beyond the reported end, the timeline in this session extends to include it. The source file stays unchanged. Rapidly stepping cancels an unfinished seek. Allow the preview to update before stepping again for exact one-frame increments.
- **Strip** loads up to six clickable thumbnails on demand. Click a thumbnail to seek. The strip samples the full video independently of export start and end.
- **Unmute** starts Windows audio monitoring during playback. The volume and mute controls affect only preview. Audio uses the first audio stream. Slower machines can have dropouts, especially while comparing high-resolution video.
- Select a region using **Next** or **Move** before changing its restoration settings. Matching overlapping masks are merged. If settings differ, avoid selecting the same pixels. Keep feathered regions with different settings in separate boxes. A conflict message identifies the regions to adjust.

## Masks and shortcuts

Save mask writes a full-size numbered grayscale PNG beside the media. White selects, black protects and gray gives partial coverage. Import mask adds a same-size PNG as one region. Use Clear before import to replace the current selection. Alpha is ignored. This exchanges raw selection coverage, excluding feathering and automatic estimates.

R selects Box, B Brush, E Erase, P Polygon and V Move. Arrow keys nudge one pixel. Use Ctrl+Z to undo and Ctrl+Y or Ctrl+Shift+Z to redo. Press 0 to fit. Scroll the inspector to reach lower controls.

## Browsing and clip export

Open a media folder and use Grid or List to browse images and videos. Switch between A–Z and Newest to sort by filename or last modified date. Folders stay first. Scroll continuously. Only the rows around the viewport create widgets and request thumbnails. Search and filters apply across the entire folder.

Thumbnails use a background FFmpeg process, one file at a time. Video frames come from around 0.8 seconds, falling back to the first frame for short clips. If a file fails to preview you can still open it. PixelVoid keeps the visible rows plus one row on each side, using spare cache slots for recent thumbnails (48 slots by default), clearing them on folder changes or when leaving the browser. No thumbnail files are written to disk.

For a short test export, pause and scrub to a start time, then choose Set start in the inspector. Scrub to the end and choose Set end. Export clip renders only this interval with the selected restoration applied. Use Reset to full video to clear it. Minimum range is 0.1 seconds. Original playback still covers the entire source.

## Which method?

- **Unblend** is for a translucent white, black or custom RGB overlay. Start near 25% opacity. Raise it if a faint trace remains. Lower it if the logo becomes a negative. Without a mask the adjustment applies to the entire selection, including gaps.
- **Learn logo shape** is experimental for stationary white or black marks on moving backgrounds. Include some clean background inside the box. It samples 12 positions and estimates a relative opacity mask from brightness extremes. This can take time when seeking in long clips. The slider controls peak opacity. Check several positions before export. Clear the mask if fixed scenery gets mistaken for lettering. Static backgrounds, moving logos, colour changes and fades can defeat the estimator.
- **Fill** interpolates the surroundings using FFmpeg delogo. Best for small marks over smooth areas. Selections can touch the image edge. Fill extends boundary pixels where an outside sample is missing. Leave clean background around the mark where possible to reduce smearing.

## Scope and limitations

SDR media only. Primary test formats are PNG and MP4. Default video settings use H.264 CRF 17 and AAC when available. Audio is included only if present. Export is not lossless. Animated images, transparency, HDR, complex rotations, attachments, chapters and subtitles are not targeted. Very large files can be slow. Each region defaults to the full exported interval. A temporary learned mask may remain after a crash. A dedicated learned video model is not included.

The interface uses Iced with tiny-skia and the Windows Segoe UI font. The window frame is supplied by the OS. Video scaling is independent of control rendering. No GPU inference is required. Windows display scaling, actual memory usage and playback performance still need native verification.

## Source build

Install stable Rust 1.89 or later and Visual Studio C++ Build Tools for the Windows MSVC target. Run Build.cmd at the source root with Windows PowerShell available. The script builds the app and the offline check runner, copies notices and writes a SHA-256 manifest. Use a clean dist folder for packaging. It copies runtime-win-x64 into dist. Supply a Windows FFmpeg executable that includes ppm, lutrgb, lut2, overlay, maskedmerge, fps, hstack, showinfo, atempo, delogo, libx264 and AAC. Put ffmpeg.exe beside the executable or on PATH. Reuse FFmpeg from the 0.1.0 package. The application invokes FFmpeg as a child process and never sends media to a service.

Run bash test.sh on Linux with rustc, FFmpeg, ffprobe and sha256sum to regenerate synthetic fixtures and exercise the processing module independently of the GUI. See src/check.rs for assertions.

Run cargo test --release --locked for selection, browser and offscreen renderer checks. Before redistributing, review the third-party terms for the components you include.


## Publisher release procedure

The source includes Sign-Release.ps1 for a publisher with an installed Windows code-signing certificate. The supplied ZIP remains unsigned. Do not put private keys in the project.

1. On Windows, run Build.cmd from a clean source tree. Run dist\Verify-Windows.cmd and dist\Check-Windows.cmd. Inspect the app at 100–200% display scaling, exercise keyboard shortcuts, reconnect speakers, and test a short export with the target drivers.
2. Compare the CPU and DirectML full model benchmarks after separate restarts. Check a handheld clip with an occlusion and a cut. Confirm playback, a cancellation and a saved profile on a second Windows installation.
3. From PowerShell in the source directory, run `./Sign-Release.ps1 -Thumbprint $thumbprint -TimestampUrl $timestampUrl -SignTool $signTool`. Supply the certificate thumbprint from CurrentUser\My, an HTTPS timestamp service approved by your issuer, and the path to Windows SDK signtool.exe. The script stages only listed files, checks their hashes, signs both executables in a temporary copy, verifies the signer and timestamp, then regenerates the manifest and creates a separate ZIP. No media is uploaded. To also build and sign the installer, append `-MakeNSIS $makeNsis` with the full path to makensis.exe. The installer is built from the signed staging directory. The generated uninstaller is unsigned.
4. Verify the final extracted archive and check the signer in Windows file properties. Keep the runtime and dependency notices with the binaries. FFmpeg and LaMa weights remain separate. Review the terms of any additional components before redistribution.
