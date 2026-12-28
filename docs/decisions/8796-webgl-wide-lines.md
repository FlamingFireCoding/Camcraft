## #8796 - The wide lines do their own screen-linear interpolation

**Decided:** `vs_wide` sends the distances across and along a line times the
clip w of the vertex, and that w as a varying of its own. `fs_wide` divides
by it. A unit test translates each stage of the viewport shader to GLSL ES
3.00 with naga, and a second one refuses a fragment stage that reads the w of
its position.

**Why:** the shader had `@interpolate(linear)`. GLSL ES has no
`noperspective`, so naga refuses it for WebGL, and the browser app stopped at
start-up on each browser without WebGPU. The quotient is linear on the screen
on each backend. The build was green, because a shader is translated only when
the app starts.

**Dropped:** the fragment's `clip.w` in place of the varying (the first
version of this change): it is 1 / w on Vulkan, Metal and GL, but w on
Direct3D 12 with naga 30 (gfx-rs/wgpu issue 4963, corrected in wgpu 31), and
the lines were not drawn there in a perspective view. A second shader for WebGL only, because the two could drift
apart. Plain varyings without the correction, because the band and the caps
bend on a line that runs away from the eye. A direct `naga` dependency for
the test: wgpu exports the same naga. The test does not run on macOS, where
wgpu has no GL backend and its naga has no GLSL writer.

**Cost to change later:** low. The change is in one shader and one test file.
