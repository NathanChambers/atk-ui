# Instrument telemetry replay

Run from the toolkit root with Python 3.10+, Pillow 9.1+ and the checkout UI release CLI.

    python -B atk-ui/tools/instrument.py atk-ui/tests/fixtures/panel.json atk-audio/tests/fixtures/samples.json
    python -B atk-ui/tools/test_instrument.py

This offline companion maps recorded state onto text fields in a fresh temporary project. Open the printed directory as an ATK UI project with session ID `replay`. The editable session holds the last state. Each sample has its own PNG plus a record in comparison.json. No game instrumentation or runtime data collection is installed.

Use `--source DIR` to read a saved project (the panel config names the session and screen). The source may be the directory from tools/creative-bench/probes/instrument.py. The tool copies the flat text elements and background through public commands. Use standalone, unrotated, solid-background screens with default fonts. Nested components, stylesheets, custom fonts, interaction flows and image layers are outside this adapter. Without a source it uses the inline template.

Pass an aligned crop using `--reference FILE.png`. A runtime capture must already be cropped and rectified to the same aspect ratio as the panel. Every sample is compared to that one image, so choose a matching state for layout tests. No camera or perspective inference is attempted.

Each row needs a strictly increasing nonnegative time in seconds and each bound field. Bindings name the element ID, field, optional Python numeric format and suffix. Call `bind(config, sample)` directly to obtain native element_patch commands for another integration. Optional region_px overrides the measurement rectangle as left, top, right, bottom in pixels. Keep adjacent labels out of this region.

The largest pixel population estimates the background. A luminance difference threshold of 12 display codes finds the ink bounds. Contrast uses the brightest and darkest repeated colours in linear luminance. The report includes edge-touch warnings, RGB mean absolute error on 0–255 and approximate angular ink height for a perpendicular view at the chosen eye distance. These metrics detect discrepancies without assessing readability by themselves.
