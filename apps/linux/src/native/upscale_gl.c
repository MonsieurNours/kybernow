// Agrandir l'image aux pixels de l'écran, puis la rendre plus nette
// (docs/agrandissement.md) : EASU et RCAS de FidelityFX Super Resolution 1.0,
// récrits pour OpenGL 2 et OpenGL ES 2, dans le contexte du rendu de SDL
// (`device/upscaler.rs`). SDL garde pour lui l'état du contexte : chaque tracé
// le rend comme il l'a trouvé.
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <SDL.h>
#include <GLES2/gl2.h>

#define KN_TIME_ELAPSED 0x88BF
#define KN_QUERY_RESULT 0x8866
#define KN_QUERY_READY 0x8867
#define KN_DISJOINT 0x8FBB
// Images en route au plus.
#define QUERIES 6

// Les fonctions du contexte de SDL : OpenGL ou OpenGL ES, jamais celles d'une
// bibliothèque liée d'avance.
#define GL_LIST(X) \
    X(GLuint, CreateShader, (GLenum)) X(void, ShaderSource, (GLuint, GLsizei, const GLchar *const *, const GLint *)) \
    X(void, CompileShader, (GLuint)) X(void, GetShaderiv, (GLuint, GLenum, GLint *)) \
    X(void, GetShaderInfoLog, (GLuint, GLsizei, GLsizei *, GLchar *)) X(void, DeleteShader, (GLuint)) \
    X(GLuint, CreateProgram, (void)) X(void, AttachShader, (GLuint, GLuint)) X(void, LinkProgram, (GLuint)) \
    X(void, BindAttribLocation, (GLuint, GLuint, const GLchar *)) X(void, GetProgramiv, (GLuint, GLenum, GLint *)) \
    X(void, DeleteProgram, (GLuint)) X(void, UseProgram, (GLuint)) X(GLint, GetUniformLocation, (GLuint, const GLchar *)) \
    X(void, Uniform1i, (GLint, GLint)) X(void, Uniform1f, (GLint, GLfloat)) X(void, Uniform2f, (GLint, GLfloat, GLfloat)) \
    X(void, GenBuffers, (GLsizei, GLuint *)) X(void, BindBuffer, (GLenum, GLuint)) X(void, DeleteBuffers, (GLsizei, const GLuint *)) \
    X(void, BufferData, (GLenum, GLsizeiptr, const void *, GLenum)) \
    X(void, EnableVertexAttribArray, (GLuint)) X(void, DisableVertexAttribArray, (GLuint)) \
    X(void, GetVertexAttribiv, (GLuint, GLenum, GLint *)) \
    X(void, VertexAttribPointer, (GLuint, GLint, GLenum, GLboolean, GLsizei, const void *)) \
    X(void, ActiveTexture, (GLenum)) X(void, GetIntegerv, (GLenum, GLint *)) X(GLboolean, IsEnabled, (GLenum)) \
    X(void, Enable, (GLenum)) X(void, Disable, (GLenum)) X(void, Viewport, (GLint, GLint, GLsizei, GLsizei)) \
    X(void, DrawArrays, (GLenum, GLint, GLsizei)) X(GLenum, GetError, (void)) X(const GLubyte *, GetString, (GLenum))

typedef struct {
#define X(ret, name, args) ret (GL_APIENTRY *name) args;
    GL_LIST(X)
#undef X
    // Le temps de la carte ; absentes : elle ne sait pas le dire.
    void (GL_APIENTRY *GenQueries)(GLsizei, GLuint *);
    void (GL_APIENTRY *DeleteQueries)(GLsizei, const GLuint *);
    void (GL_APIENTRY *BeginQuery)(GLenum, GLuint);
    void (GL_APIENTRY *EndQuery)(GLenum);
    void (GL_APIENTRY *GetQueryObjectuiv)(GLuint, GLenum, GLuint *);
    void (GL_APIENTRY *GetQueryObjectui64v)(GLuint, GLenum, uint64_t *);
} gl_t;

typedef struct {
    GLuint program;
    GLint from, to, sharpness;
} pass_t;

typedef struct {
    gl_t gl;
    pass_t easu, rcas;
    GLuint vbo;
    GLuint queries[QUERIES];
    int running[QUERIES], next, open, es;
} kn_upscale_gl;

static const char *VS =
    "attribute vec2 a_pos;\n"
    "void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }\n";

static const char *HEAD =
    "#ifdef GL_ES\n"
    "precision highp float;\n"
    "#endif\n"
    "uniform sampler2D img;\n"
    "uniform vec2 from;\n"
    "uniform vec2 to;\n"
    "uniform float sharpness;\n"
    "vec3 at(vec2 p) { return texture2D(img, (clamp(p, vec2(0.0), from - 1.0) + 0.5) / from).rgb; }\n";

static const char *EASU =
    "float luma(vec3 c) { return c.g + 0.5 * (c.r + c.b); }\n"
    "void toward(inout vec2 dir, inout float len, float w, float a, float b, float c, float d, float e) {\n"
    "    float dc = d - c;\n"
    "    float cb = c - b;\n"
    "    float x = d - b;\n"
    "    float lx = clamp(abs(x) / max(max(abs(dc), abs(cb)), 1e-5), 0.0, 1.0);\n"
    "    float ec = e - c;\n"
    "    float ca = c - a;\n"
    "    float y = e - a;\n"
    "    float ly = clamp(abs(y) / max(max(abs(ec), abs(ca)), 1e-5), 0.0, 1.0);\n"
    "    dir += vec2(x, y) * w;\n"
    "    len += (lx * lx + ly * ly) * w;\n"
    "}\n"
    "void tap(inout vec3 sum, inout float total, vec2 off, vec2 dir, vec2 len, float lob, float clp, vec3 c) {\n"
    "    vec2 v = vec2(dot(off, dir), dot(off, vec2(-dir.y, dir.x))) * len;\n"
    "    float d2 = min(dot(v, v), clp);\n"
    "    float wb = 0.4 * d2 - 1.0;\n"
    "    float wa = lob * d2 - 1.0;\n"
    "    wb *= wb;\n"
    "    wa *= wa;\n"
    "    float w = (1.5625 * wb - 0.5625) * wa;\n"
    "    sum += c * w;\n"
    "    total += w;\n"
    "}\n"
    // Les douze voisins :   b c
    //                     e f g h
    //                     i j k l
    //                       n o
    "void main() {\n"
    "    vec2 pp = gl_FragCoord.xy * from / to - 0.5;\n"
    "    vec2 s = floor(pp);\n"
    "    pp -= s;\n"
    "    vec3 b = at(s + vec2(0.0, -1.0)); vec3 c = at(s + vec2(1.0, -1.0));\n"
    "    vec3 e = at(s + vec2(-1.0, 0.0)); vec3 f = at(s); vec3 g = at(s + vec2(1.0, 0.0)); vec3 h = at(s + vec2(2.0, 0.0));\n"
    "    vec3 i = at(s + vec2(-1.0, 1.0)); vec3 j = at(s + vec2(0.0, 1.0)); vec3 k = at(s + vec2(1.0, 1.0)); vec3 l = at(s + vec2(2.0, 1.0));\n"
    "    vec3 n = at(s + vec2(0.0, 2.0)); vec3 o = at(s + vec2(1.0, 2.0));\n"
    "    float bl = luma(b); float cl = luma(c); float el = luma(e); float fl = luma(f); float gl = luma(g); float hl = luma(h);\n"
    "    float il = luma(i); float jl = luma(j); float kl = luma(k); float ll = luma(l); float nl = luma(n); float ol = luma(o);\n"
    "    vec2 dir = vec2(0.0);\n"
    "    float len = 0.0;\n"
    "    toward(dir, len, (1.0 - pp.x) * (1.0 - pp.y), bl, el, fl, gl, jl);\n"
    "    toward(dir, len, pp.x * (1.0 - pp.y), cl, fl, gl, hl, kl);\n"
    "    toward(dir, len, (1.0 - pp.x) * pp.y, fl, il, jl, kl, nl);\n"
    "    toward(dir, len, pp.x * pp.y, gl, jl, kl, ll, ol);\n"
    "    float d2 = dot(dir, dir);\n"
    "    dir = d2 < 1.0 / 32768.0 ? vec2(1.0, 0.0) : dir / sqrt(max(d2, 1e-9));\n"
    "    len *= 0.5;\n"
    "    len *= len;\n"
    "    float stretch = dot(dir, dir) / max(abs(dir.x), abs(dir.y));\n"
    "    vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);\n"
    "    float lob = 0.5 - 0.29 * len;\n"
    "    float clp = 1.0 / lob;\n"
    "    vec3 sum = vec3(0.0);\n"
    "    float total = 0.0;\n"
    "    tap(sum, total, vec2(0.0, -1.0) - pp, dir, len2, lob, clp, b);\n"
    "    tap(sum, total, vec2(1.0, -1.0) - pp, dir, len2, lob, clp, c);\n"
    "    tap(sum, total, vec2(-1.0, 0.0) - pp, dir, len2, lob, clp, e);\n"
    "    tap(sum, total, -pp, dir, len2, lob, clp, f);\n"
    "    tap(sum, total, vec2(1.0, 0.0) - pp, dir, len2, lob, clp, g);\n"
    "    tap(sum, total, vec2(2.0, 0.0) - pp, dir, len2, lob, clp, h);\n"
    "    tap(sum, total, vec2(-1.0, 1.0) - pp, dir, len2, lob, clp, i);\n"
    "    tap(sum, total, vec2(0.0, 1.0) - pp, dir, len2, lob, clp, j);\n"
    "    tap(sum, total, vec2(1.0, 1.0) - pp, dir, len2, lob, clp, k);\n"
    "    tap(sum, total, vec2(2.0, 1.0) - pp, dir, len2, lob, clp, l);\n"
    "    tap(sum, total, vec2(0.0, 2.0) - pp, dir, len2, lob, clp, n);\n"
    "    tap(sum, total, vec2(1.0, 2.0) - pp, dir, len2, lob, clp, o);\n"
    // Jamais plus clair ni plus sombre que les quatre pixels autour.
    "    vec3 lo = min(min(f, g), min(j, k));\n"
    "    vec3 hi = max(max(f, g), max(j, k));\n"
    "    gl_FragColor = vec4(clamp(sum / total, lo, hi), 1.0);\n"
    "}\n";

// La même netteté, à la même échelle, que l'app Mac (`Upscaler.swift`).
static const char *RCAS =
    "void main() {\n"
    "    vec2 p = floor(gl_FragCoord.xy);\n"
    "    vec3 e = at(p);\n"
    "    vec3 b = at(p + vec2(0.0, -1.0)); vec3 d = at(p + vec2(-1.0, 0.0));\n"
    "    vec3 f = at(p + vec2(1.0, 0.0)); vec3 h = at(p + vec2(0.0, 1.0));\n"
    "    vec3 lo = min(min(b, d), min(f, h));\n"
    "    vec3 hi = max(max(b, d), max(f, h));\n"
    "    vec3 hitMin = lo / (4.0 * hi + 1e-5);\n"
    "    vec3 hitMax = (1.0 - hi) / (4.0 * lo - 4.0 - 1e-5);\n"
    "    vec3 lobes = max(-hitMin, hitMax);\n"
    "    float lobe = max(-0.1875, min(max(max(lobes.r, lobes.g), lobes.b), 0.0)) * sharpness;\n"
    "    gl_FragColor = vec4(clamp((lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0), 0.0, 1.0), 1.0);\n"
    "}\n";

static GLuint compile(gl_t *gl, GLenum kind, const char *head, const char *body, char *err, int errlen) {
    const char *parts[2] = { head, body };
    GLuint s = gl->CreateShader(kind);
    gl->ShaderSource(s, 2, parts, NULL);
    gl->CompileShader(s);
    GLint ok = 0;
    gl->GetShaderiv(s, GL_COMPILE_STATUS, &ok);
    if (ok) return s;
    char log[512] = {0};
    gl->GetShaderInfoLog(s, sizeof log, NULL, log);
    snprintf(err, errlen, "shader : %s", log);
    gl->DeleteShader(s);
    return 0;
}

static int link_pass(kn_upscale_gl *g, pass_t *p, const char *body, char *err, int errlen) {
    gl_t *gl = &g->gl;
    GLuint vs = compile(gl, GL_VERTEX_SHADER, "", VS, err, errlen);
    if (!vs) return -1;
    GLuint fs = compile(gl, GL_FRAGMENT_SHADER, HEAD, body, err, errlen);
    if (!fs) { gl->DeleteShader(vs); return -1; }
    p->program = gl->CreateProgram();
    gl->AttachShader(p->program, vs);
    gl->AttachShader(p->program, fs);
    gl->BindAttribLocation(p->program, 0, "a_pos");
    gl->LinkProgram(p->program);
    gl->DeleteShader(vs);
    gl->DeleteShader(fs);
    GLint ok = 0;
    gl->GetProgramiv(p->program, GL_LINK_STATUS, &ok);
    if (!ok) { snprintf(err, errlen, "programme refusé"); return -1; }
    p->from = gl->GetUniformLocation(p->program, "from");
    p->to = gl->GetUniformLocation(p->program, "to");
    p->sharpness = gl->GetUniformLocation(p->program, "sharpness");
    return 0;
}

void kn_upscale_gl_close(kn_upscale_gl *g) {
    if (!g) return;
    if (g->easu.program) g->gl.DeleteProgram(g->easu.program);
    if (g->rcas.program) g->gl.DeleteProgram(g->rcas.program);
    if (g->vbo) g->gl.DeleteBuffers(1, &g->vbo);
    if (g->queries[0]) g->gl.DeleteQueries(QUERIES, g->queries);
    free(g);
}

// Dans le contexte courant du rendu de SDL. NULL : il ne sait pas, `err` dit pourquoi. `software` : accepter aussi un
// rendu par le processeur (essais), toujours trop lent pour agrandir.
kn_upscale_gl *kn_upscale_gl_open(int es, int software, char *err, int errlen) {
    kn_upscale_gl *g = calloc(1, sizeof *g);
    if (!g) return NULL;
    gl_t *gl = &g->gl;
    g->open = -1;
    g->es = es;
#define X(ret, name, args) \
    if (!(*(void **)&gl->name = SDL_GL_GetProcAddress("gl" #name))) { snprintf(err, errlen, "gl" #name " absente"); free(g); return NULL; }
    GL_LIST(X)
#undef X
    const char *card = (const char *)gl->GetString(GL_RENDERER);
    static const char *const SLOW[] = { "llvmpipe", "softpipe", "swrast", "SwiftShader", "Software Rasterizer" };
    for (size_t i = 0; !software && card && i < sizeof SLOW / sizeof *SLOW; i++) {
        if (strstr(card, SLOW[i])) { snprintf(err, errlen, "rendu par le processeur (%s)", card); free(g); return NULL; }
    }
    // Une requête de temps : l'extension d'OpenGL ES, ou celle d'OpenGL.
    const char *end = es ? "EXT" : "";
    if (!SDL_GL_ExtensionSupported(es ? "GL_EXT_disjoint_timer_query" : "GL_ARB_timer_query")) {
        snprintf(err, errlen, "la carte ne dit pas combien de temps elle dessine");
        free(g);
        return NULL;
    }
    char name[48];
#define Q(field) \
    snprintf(name, sizeof name, "gl" #field "%s", end); \
    if (!(*(void **)&gl->field = SDL_GL_GetProcAddress(name))) { snprintf(err, errlen, "%s absente", name); free(g); return NULL; }
    Q(GenQueries) Q(DeleteQueries) Q(BeginQuery) Q(EndQuery) Q(GetQueryObjectuiv) Q(GetQueryObjectui64v)
#undef Q
    GLint program = 0, buffer = 0;
    gl->GetIntegerv(GL_CURRENT_PROGRAM, &program);
    gl->GetIntegerv(GL_ARRAY_BUFFER_BINDING, &buffer);
    int bad = link_pass(g, &g->easu, EASU, err, errlen) || link_pass(g, &g->rcas, RCAS, err, errlen);
    if (!bad) {
        static const float quad[8] = { -1, -1, 1, -1, -1, 1, 1, 1 };
        gl->GenBuffers(1, &g->vbo);
        gl->BindBuffer(GL_ARRAY_BUFFER, g->vbo);
        gl->BufferData(GL_ARRAY_BUFFER, sizeof quad, quad, GL_STATIC_DRAW);
        gl->GenQueries(QUERIES, g->queries);
        for (int i = 0; i < 2; i++) {
            pass_t *p = i ? &g->rcas : &g->easu;
            gl->UseProgram(p->program);
            gl->Uniform1i(gl->GetUniformLocation(p->program, "img"), 0);
        }
    }
    gl->BindBuffer(GL_ARRAY_BUFFER, (GLuint)buffer);
    gl->UseProgram((GLuint)program);
    while (gl->GetError() != GL_NO_ERROR) {}
    if (bad) { kn_upscale_gl_close(g); return NULL; }
    return g;
}

// Une passe : la texture liée à l'unité 0 (`fw` × `fh`) vers la cible courante
// (`tw` × `th`), entière. `sharpen` : la netteté ; sinon, l'agrandissement.
int kn_upscale_gl_draw(kn_upscale_gl *g, int sharpen, int fw, int fh, int tw, int th, float sharpness) {
    gl_t *gl = &g->gl;
    GLint program, buffer, unit, view[4], attribute = 0;
    gl->GetIntegerv(GL_CURRENT_PROGRAM, &program);
    gl->GetIntegerv(GL_ARRAY_BUFFER_BINDING, &buffer);
    gl->GetIntegerv(GL_ACTIVE_TEXTURE, &unit);
    gl->GetIntegerv(GL_VIEWPORT, view);
    gl->GetVertexAttribiv(0, GL_VERTEX_ATTRIB_ARRAY_ENABLED, &attribute);
    GLboolean blend = gl->IsEnabled(GL_BLEND), scissor = gl->IsEnabled(GL_SCISSOR_TEST);
    while (gl->GetError() != GL_NO_ERROR) {}

    pass_t *p = sharpen ? &g->rcas : &g->easu;
    gl->Disable(GL_BLEND);
    gl->Disable(GL_SCISSOR_TEST);
    gl->Viewport(0, 0, tw, th);
    gl->UseProgram(p->program);
    gl->Uniform2f(p->from, (float)fw, (float)fh);
    if (p->to >= 0) gl->Uniform2f(p->to, (float)tw, (float)th);
    if (p->sharpness >= 0) gl->Uniform1f(p->sharpness, sharpness);
    gl->BindBuffer(GL_ARRAY_BUFFER, g->vbo);
    gl->EnableVertexAttribArray(0);
    gl->VertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, NULL);
    gl->DrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    int ok = gl->GetError() == GL_NO_ERROR;

    if (!attribute) gl->DisableVertexAttribArray(0);
    gl->BindBuffer(GL_ARRAY_BUFFER, (GLuint)buffer);
    gl->UseProgram((GLuint)program);
    gl->ActiveTexture((GLenum)unit);
    gl->Viewport(view[0], view[1], view[2], view[3]);
    if (blend) gl->Enable(GL_BLEND);
    if (scissor) gl->Enable(GL_SCISSOR_TEST);
    return ok ? 0 : -1;
}

// Avant le tracé d'une image. Toutes les requêtes en route : elle n'est pas comptée.
void kn_upscale_gl_begin(kn_upscale_gl *g) {
    if (g->open >= 0 || g->running[g->next]) return;
    g->open = g->next;
    g->gl.BeginQuery(KN_TIME_ELAPSED, g->queries[g->open]);
}

void kn_upscale_gl_end(kn_upscale_gl *g) {
    if (g->open < 0) return;
    g->gl.EndQuery(KN_TIME_ELAPSED);
    g->running[g->open] = 1;
    g->next = (g->open + 1) % QUERIES;
    g->open = -1;
}

// Le temps de la plus ancienne image dont la réponse est là (ms) ; 0 : aucune. Sans jamais attendre la carte.
double kn_upscale_gl_answer(kn_upscale_gl *g) {
    for (int k = 0; k < QUERIES; k++) {
        int i = (g->next + k) % QUERIES;
        if (!g->running[i]) continue;
        GLuint ready = 0;
        g->gl.GetQueryObjectuiv(g->queries[i], KN_QUERY_READY, &ready);
        if (!ready) return 0;
        uint64_t ns = 0;
        g->gl.GetQueryObjectui64v(g->queries[i], KN_QUERY_RESULT, &ns);
        g->running[i] = 0;
        // L'horloge de la carte a changé d'allure entre-temps : rien à en tirer.
        GLint disjoint = 0;
        if (g->es) g->gl.GetIntegerv(KN_DISJOINT, &disjoint);
        if (ns && !disjoint) return (double)ns / 1e6;
    }
    return 0;
}
