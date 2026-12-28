#version 300 es
precision highp float;precision highp int;precision highp sampler2D;
in vec2 q;out vec4 o_;
uniform vec4 N[9];
uniform sampler2D im,cx,cy,gc,dc,lu,fa,de,so;
#define LIT(t,u,l) textureLod(t,u,l)
#define LIT_CARTE(t,u) texelFetch(t,ivec2((u)*vec2(textureSize(t,0))),0).rg
