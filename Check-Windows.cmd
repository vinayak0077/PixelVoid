@echo off
setlocal
cd /d "%~dp0"
if not exist "Checks\PixelVoidChecks.exe" (
    echo Extract the complete update before running this check.
    pause
    exit /b 1
)
if /i "%~1"=="--report" (
    echo Running local hardware checks. Full LaMa checks may take several minutes.
    start "" /wait "%~dp0PixelVoid.exe" --diagnostics
    if errorlevel 1 (
        echo Report incomplete. Check write access and available memory.
        exit /b 1
    )
    echo Open the new PixelVoid-Diagnostics report in this folder.
    exit /b 0
)
echo Running offline Windows checks. Large mask tests can take a moment.
set "PIXELVOID_CAPTURE="
"Checks\PixelVoidChecks.exe" --test-threads=1 --nocapture wide_jump_track variable_pts_rgb_roundtrip bidirectional_exposed_background learned_long_flow multi_region_lookahead command_search halo_light flow_local shadow_clips batch_filtered_retry pace_handles_slow_frames sample_windows_stay_in_trim export_budget export_presets lossless_rgb_capability diagnostics_preserves repeated_timestamps residual_motion review_preferences_migrate benchmark_detects_bad_repairs ai::history::tests blur_preserves exact_long_trim pose_profile_round_trip pose_interpolation audio_hold_resume ai_video_profile_round_trip paired_rows overlap_covers missing_lama_prompt keyboard_opacity reduced_patch_averages_detail editor::overlay_tests media::review_clock media::seek::tests tracking::extended_recovery ui_tests::render_editor opacity_graph:: selection::skip_tests
if errorlevel 1 (
    echo A check failed. Review the output above.
    pause
    exit /b 1
)
echo Checks passed. This does not test live sound or physical display behavior.
pause
