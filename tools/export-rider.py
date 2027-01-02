"""Export the default Winter Valley outfit from the open Blender source."""

import os
import tempfile
from pathlib import Path

import bpy


scene = bpy.data.scenes["01 | Rider Workshop"]
bpy.context.window.scene = scene
rig = scene.objects["Winter Valley Rider"]
slots = (
    "00 · Armature and base",
    "01 · Jacket | Ember shell",
    "02 · Trousers | Slate bib",
    "03 · Gloves | Insulated leather",
    "04 · Boots | Snow boots",
    "05 · Headwear | Ivory helmet",
)
bpy.ops.object.select_all(action="DESELECT")
for slot in slots:
    collection = bpy.data.collections[slot]
    collection.hide_viewport = False
    for obj in collection.objects:
        if obj != rig and (
            obj.type != "MESH"
            or not any(mod.type == "ARMATURE" and mod.object == rig for mod in obj.modifiers)
        ):
            raise ValueError(f"{obj.name} is not bound to the rider rig")
        obj.hide_set(False)
        obj.select_set(True)
        if not obj.select_get():
            raise ValueError(f"{obj.name} is excluded from the workshop view layer")
bpy.context.view_layer.objects.active = rig
scene.frame_set(scene.frame_start)

output = Path(__file__).resolve().parents[1] / "assets" / "models" / "winter_valley_rider.glb"
with tempfile.TemporaryDirectory(dir=output.parent) as folder:
    pending = Path(folder) / output.name
    result = bpy.ops.export_scene.gltf(
        filepath=str(pending),
        export_format="GLB",
        use_active_scene=True,
        use_selection=True,
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_yup=True,
    )
    if "FINISHED" not in result or not pending.is_file():
        raise RuntimeError("Rider export failed")
    os.replace(pending, output)
