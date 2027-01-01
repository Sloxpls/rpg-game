"""Run with Blender in background mode. See docs/ASSET_PIPELINE.md."""
import os
import re
import sys
import tempfile
from pathlib import Path

import bpy

model, root_name = sys.argv[sys.argv.index("--") + 1:]
if not re.fullmatch("[a-z0-9_]+", model):
    raise ValueError("Invalid model ID")
root = bpy.context.scene.objects[root_name]
if root.parent or root.type != 'EMPTY':
    raise ValueError("Choose the top-level vehicle empty")
bpy.ops.object.select_all(action='DESELECT')
for obj in [root, *root.children_recursive]:
    if obj.type not in {'MESH', 'EMPTY'}:
        raise ValueError(f"Unexpected object {obj.name}")
    obj.hide_set(False)
    obj.select_set(True)
    if not obj.select_get():
        raise ValueError(f"Excluded object {obj.name}")
root.location = (0, 0, 0)
bpy.context.view_layer.objects.active = root
for part in ("Ski.L", "Ski.R", "Handlebar"):
    matches = [o for o in root.children_recursive if o.name.split(" | ")[-1] == part]
    if len(matches) != 1 or matches[0].parent != root:
        raise ValueError(f"Expected one direct child named {part}")
if not any(o.name.endswith("Idlers 01") for o in root.children):
    raise ValueError("Missing idler axle")
out = Path(__file__).resolve().parents[1] / "assets" / "models"
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=out) as folder:
    path = Path(folder) / (model + ".glb")
    result = bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", use_selection=True,
        export_animations=False, export_yup=True, export_apply=True,
    )
    if 'FINISHED' not in result or not path.is_file():
        raise RuntimeError("Export failed")
    os.replace(path, out / path.name)
