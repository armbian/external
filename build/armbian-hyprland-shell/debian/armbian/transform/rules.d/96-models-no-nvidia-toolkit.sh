# Model setup: upstream adds nvidia-container-toolkit on NVIDIA machines.
# Armbian provides the NVIDIA drivers with its own extension. Model setup
# installs podman and crun only.
. "$TRANSFORM_LIB"

replace bin/omarchy-models '  if omarchy-hw-nvidia; then
    packages+=(nvidia-container-toolkit)
  fi
' '  # Armbian: NVIDIA support comes from the Armbian NVIDIA extension.
' 1
