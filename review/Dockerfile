# Blender with the AMD HIP runtime, so that the review pictures render on a Radeon (beelink-black). h3d-parts is the
# harness3d toolbox image. Build there: docker build --network host -t h3d-parts-gpu - < Dockerfile
FROM h3d-parts
USER root
RUN apt-get update && apt-get install -y --no-install-recommends curl gnupg ca-certificates \
 && curl -fsSL https://repo.radeon.com/rocm/rocm.gpg.key | gpg --dearmor -o /usr/share/keyrings/rocm.gpg \
 && echo "deb [arch=amd64 signed-by=/usr/share/keyrings/rocm.gpg] https://repo.radeon.com/rocm/apt/6.4.3 jammy main" > /etc/apt/sources.list.d/rocm.list \
 && printf "Package: *\nPin: release o=repo.radeon.com\nPin-Priority: 600\n" > /etc/apt/preferences.d/rocm \
 && apt-get update && apt-get install -y --no-install-recommends hip-runtime-amd \
 && echo /opt/rocm/lib > /etc/ld.so.conf.d/rocm.conf && ldconfig && rm -rf /var/lib/apt/lists/*
USER 1000
