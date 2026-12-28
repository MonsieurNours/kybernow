#version 100
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 q;
uniform vec4 N[8];
uniform sampler2D im,gc,dc,de,so;
#define LIT(t,u,l) texture2D(t,u)
