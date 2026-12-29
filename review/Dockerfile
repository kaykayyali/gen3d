# Blender with the AMD HIP runtime, so that the review pictures render on a Radeon. gen3d-parts is the
# gen3d review toolbox image. Build there: docker build --network host -t gen3d-parts-gpu - < Dockerfile
FROM gen3d-parts
USER root
RUN apt-get update && apt-get install -y --no-install-recommends curl gnupg ca-certificates \
 && curl -fsSL https://repo.radeon.com/rocm/rocm.gpg.key | gpg --dearmor -o /usr/share/keyrings/rocm.gpg \
 && echo "deb [arch=amd64 signed-by=/usr/share/keyrings/rocm.gpg] https://repo.radeon.com/rocm/apt/6.4.3 jammy main" > /etc/apt/sources.list.d/rocm.list \
 && printf "Package: *\nPin: release o=repo.radeon.com\nPin-Priority: 600\n" > /etc/apt/preferences.d/rocm \
 && apt-get update && apt-get install -y --no-install-recommends hip-runtime-amd \
 && echo /opt/rocm/lib > /etc/ld.so.conf.d/rocm.conf && ldconfig && rm -rf /var/lib/apt/lists/*
USER 1000
