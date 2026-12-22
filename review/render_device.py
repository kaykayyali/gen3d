"""Which device Cycles renders on: the machine's graphics card, whatever make it is (Kay, 2026-12-22: "by default we should
be looking to run the Blender jobs on GPU"). On the processor only where Cycles finds no card, and then it says so."""
import bpy


def device():
    p = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "ONEAPI", "METAL"):
        try: p.compute_device_type = kind
        except TypeError: continue   # not in this build
        p.refresh_devices()
        cards = [d for d in p.devices if d.type == kind]
        if cards:
            for d in p.devices: d.use = d.type == kind
            print("RENDER on the GPU:", kind, ", ".join(d.name for d in cards)); return "GPU"
    print("RENDER WARNING: on the CPU, slower: Cycles finds no graphics card here"); return "CPU"
