"""Export the Winter Valley rider and its interchangeable outfit meshes."""

import os
import tempfile
from pathlib import Path

import bpy


scene = bpy.data.scenes["01 | Rider Workshop"]
bpy.context.window.scene = scene
rig = scene.objects["Winter Valley Rider"]
slots = {
    "00 · Armature and base": None,
    "01 · Jacket | Ember shell": "Wardrobe_Jacket_Ember",
    "01 · Jacket | Fjord anorak": "Wardrobe_Jacket_Fjord",
    "02 · Trousers | Slate bib": None,
    "03 · Gloves | Insulated leather": None,
    "04 · Boots | Snow boots": None,
    "05 · Headwear | Ivory helmet": "Wardrobe_Headwear_Helmet",
    "05 · Headwear | Rib-knit cap": "Wardrobe_Headwear_Beanie",
}
bpy.ops.object.select_all(action="DESELECT")
for slot, node_id in slots.items():
    collection = bpy.data.collections[slot]
    collection.hide_viewport = False
    bpy.context.view_layer.update()
    if node_id and len(collection.objects) != 1:
        raise ValueError(f"{slot} needs one skinned clothing mesh")
    for obj in collection.objects:
        if obj != rig and (
            obj.type != "MESH"
            or not any(mod.type == "ARMATURE" and mod.object == rig for mod in obj.modifiers)
        ):
            raise ValueError(f"{obj.name} is not bound to the rider rig")
        if node_id:
            obj.name = node_id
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
