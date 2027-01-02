#version 450
#extension GL_GOOGLE_include_directive : require
// L'image agrandie aux pixels de l'écran (docs/agrandissement.md), dans Vulkan.
layout(binding = 0) uniform sampler2D img;
layout(push_constant) uniform Push {
	vec2 from;
	vec2 to;
	float sharpness;
} push;
#define FROM push.from
#define TO push.to
#define SHARPNESS push.sharpness
layout(location = 0) out vec4 color;
#include "../../shaders/fsr.glsl"
void main() { color = vec4(easu(floor(gl_FragCoord.xy)), 1.0); }
