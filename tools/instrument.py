"""Replay telemetry through an ATK UI text panel and measure the rendered crop."""
import argparse
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageStat

CLI = Path(__file__).resolve().parents[1] / "target/release" / (
    "atk-ui-cli.exe" if os.name == "nt" else "atk-ui-cli")


def invoke(project, command, session="replay"):
    proc = subprocess.run([CLI, "--project", project, "--session", session],
                          input=json.dumps(command, allow_nan=False), capture_output=True,
                          encoding="utf-8", cwd=project, timeout=45)
    replies = [json.loads(line) for line in proc.stdout.splitlines()]
    if proc.returncode or not replies or any(not row["ok"] for row in replies):
        raise RuntimeError(proc.stderr[-500:] + proc.stdout[-500:])
    return replies[-1]["result"]


def luminance(rgb):
    def linear(v):
        v /= 255
        return v/12.92 if v <= .04045 else ((v+.055)/1.055)**2.4
    return sum(linear(x)*w for x, w in zip(rgb, (.2126, .7152, .0722)))


def measure(image, rect, mm_per_px, distance):
    crop = image.crop(rect)
    pixels = crop.getcolors(crop.width*crop.height)
    background = max(pixels)[1]
    mask = ImageChops.difference(crop, Image.new("RGB", crop.size, background))
    box = mask.convert("L").point(lambda x: 255 if x > 12 else 0).getbbox()
    if not box:
        return {"warning": "empty or very low contrast"}
    values = [luminance(rgb) for count, rgb in pixels if count > 1]
    lo, hi = min(values), max(values)
    height = (box[3]-box[1])*mm_per_px
    return {"ink_box_px": box, "ink_height_mm": height,
            "arcmin": round(120*math.degrees(math.atan(height/(2*distance))), 2),
            "contrast": round((hi+.05)/(lo+.05), 2),
            "touches_edge": min(box[0], box[1], crop.width-box[2], crop.height-box[3]) == 0}


def bind(config, sample):
    changes = []
    for key, spec in config["bindings"].items():
        value = sample[spec["field"]]
        text = format(value, spec.get("format", "")) + spec.get("suffix", "")
        changes.append({"command": "element_patch", "screen": config["screen"],
                        "id": key, "changes": {"text": text}})
    return changes


def replay(config, samples, reference=None, source=None):
    if not samples or not config["bindings"]:
        raise ValueError("expected samples and bindings")
    if source:
        saved = invoke(Path(source).resolve(), {"command": "session_inspect"}, config["session"])
        screen = next(s for s in saved["screens"] if s["id"] == config["screen"])
    else:
        screen = config["template"]
    if any(item["type"] != "text" for item in screen["elements"]):
        raise ValueError("only standalone text panels are supported")
    w, h = screen["width"], screen["height"]
    distance = config["eye_distance_mm"]
    scale = config["width_mm"]/w
    if not (0 < distance < math.inf and 0 < scale < math.inf):
        raise ValueError("invalid physical dimensions")
    elements = {e["id"]: e for e in screen["elements"]}
    regions = {}
    for key in config["bindings"]:
        e = elements[key]
        rect = tuple(round(x) for x in (e["x"], e["y"], e["x"]+e["width"], e["y"]+e["height"]))
        rect = tuple(config["bindings"][key].get("region_px", rect))
        if not (0 <= rect[0] < rect[2] <= w and 0 <= rect[1] < rect[3] <= h):
            raise ValueError("off-screen region " + key)
        regions[key] = rect

    project = Path(tempfile.mkdtemp(prefix="atk-panel-"))
    panel = config["screen"]
    invoke(project, [{"command": "session_start", "name": "Telemetry replay"},
                     {"command": "screen_set", "id": panel, "width": w, "height": h,
                      "background": screen["background"]},
                     *[dict(item, command="element_set", screen=panel)
                       for item in elements.values()]])
    ref = None
    if reference:
        with Image.open(reference) as image:
            if image.width*h != image.height*w:
                raise ValueError("reference must be a rectified panel of matching aspect")
            ref = image.convert("RGB").resize((int(w), int(h)), Image.Resampling.LANCZOS)
    frames = []
    previous = -1
    for i, sample in enumerate(samples):
        t = sample["time"]
        if not (0 <= t < math.inf and t > previous):
            raise ValueError("sample times must increase")
        previous = t
        changes = bind(config, sample)
        invoke(project, {"command": "batch", "commands": changes})
        path = f"panel-{i:03}.png"
        invoke(project, {"command": "session_render", "format": "png",
                         "screen": panel, "path": path})
        with Image.open(project / path) as rendered:
            image = rendered.convert("RGB")
        if image.size != (w, h):
            raise ValueError("expected one pixel per screen unit")
        metrics = {key: measure(image, rect, scale, distance) for key, rect in regions.items()}
        if ref:
            for key, rect in regions.items():
                metrics[key]["reference"] = measure(ref, rect, scale, distance)
                diff = ImageChops.difference(image.crop(rect), ref.crop(rect))
                metrics[key]["mean_rgb_error"] = round(sum(ImageStat.Stat(diff).mean)/3, 2)
        frames.append({"time": t, "path": path, "metrics": metrics,
                       "text": {op["id"]: op["changes"]["text"] for op in changes}})
    if not invoke(project, {"command": "session_validate"})["valid"]:
        raise ValueError("invalid saved session")
    report = {"project": str(project), "frames": frames}
    (project / "comparison.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", type=Path)
    parser.add_argument("telemetry", type=Path)
    parser.add_argument("--source", type=Path)
    parser.add_argument("--reference", type=Path)
    args = parser.parse_args()
    print(replay(json.loads(args.config.read_text(encoding="utf-8-sig")),
                 json.loads(args.telemetry.read_text(encoding="utf-8-sig")),
                 args.reference, args.source)["project"])
