/* Native-pixel glyph coverage, adapted from 37715/retrocycles rLightFont.cpp.
 * GPL-2.0-or-later. Windows owns font parsing and rasterization. */
#define COBJMACROS
#include <windows.h>
#include <dwrite.h>
#include <stdlib.h>
#include <math.h>

typedef struct {
    IDWriteFactory *factory;
    IDWriteFontFace *face;
    DWRITE_FONT_METRICS metrics;
} RclFont;
typedef struct { int advance, ascent, left, top, width, height; } RclGlyph;
static const GUID factory_id = {0xb859ee5a,0xd838,0x4b5b,{0xa2,0xe8,0x1a,0xdc,0x7d,0x93,0xdb,0x48}};

void rcl_font_close(RclFont *font) {
    if (!font) return;
    if (font->face) IDWriteFontFace_Release(font->face);
    if (font->factory) IDWriteFactory_Release(font->factory);
    free(font);
}
RclFont *rcl_font_open(const WCHAR *path) {
    RclFont *font = calloc(1, sizeof(*font));
    IDWriteFontFile *file = NULL;
    BOOL supported = FALSE;
    DWRITE_FONT_FILE_TYPE type;
    DWRITE_FONT_FACE_TYPE face_type;
    UINT32 faces = 0;
    if (!font) return NULL;
    HRESULT hr = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED, &factory_id, (IUnknown **)&font->factory);
    if (SUCCEEDED(hr)) hr = IDWriteFactory_CreateFontFileReference(font->factory, path, NULL, &file);
    if (SUCCEEDED(hr)) hr = IDWriteFontFile_Analyze(file, &supported, &type, &face_type, &faces);
    if (SUCCEEDED(hr) && supported && faces)
        hr = IDWriteFactory_CreateFontFace(font->factory, face_type, 1, &file, 0, DWRITE_FONT_SIMULATIONS_NONE, &font->face);
    if (file) IDWriteFontFile_Release(file);
    if (FAILED(hr) || !font->face) { rcl_font_close(font); return NULL; }
    IDWriteFontFace_GetMetrics(font->face, &font->metrics);
    if (!font->metrics.designUnitsPerEm) { rcl_font_close(font); return NULL; }
    return font;
}
int rcl_font_measure(RclFont *font, UINT32 code, int pixels, RclGlyph *out) {
    UINT16 index = 0;
    DWRITE_GLYPH_METRICS metric = {0};
    if (!font || pixels < 1 || pixels > 96 || code > 255) return 0;
    if (FAILED(IDWriteFontFace_GetGlyphIndices(font->face, &code, 1, &index)) ||
        FAILED(IDWriteFontFace_GetDesignGlyphMetrics(font->face, &index, 1, &metric, FALSE))) return 0;
    *out = (RclGlyph){0};
    out->advance = (int)round((double)metric.advanceWidth * pixels / font->metrics.designUnitsPerEm);
    if (out->advance < 1) out->advance = 1;
    out->ascent = (int)round((double)font->metrics.ascent * pixels / font->metrics.designUnitsPerEm);
    return 1;
}
int rcl_font_units(RclFont *font, UINT32 code, int *out) {
    UINT16 index = 0;
    DWRITE_GLYPH_METRICS metric = {0};
    if (!font || code > 255 || FAILED(IDWriteFontFace_GetGlyphIndices(font->face, &code, 1, &index)) ||
        FAILED(IDWriteFontFace_GetDesignGlyphMetrics(font->face, &index, 1, &metric, FALSE))) return 0;
    out[0] = metric.advanceWidth; out[1] = font->metrics.ascent; out[2] = font->metrics.designUnitsPerEm;
    return 1;
}
/* The caller owns a bounded 256x256 single-channel buffer. */
int rcl_font_raster(RclFont *font, UINT32 code, int pixels, RclGlyph *out, BYTE *alpha) {
    UINT16 index = 0;
    if (!rcl_font_measure(font, code, pixels, out)) return 0;
    if (FAILED(IDWriteFontFace_GetGlyphIndices(font->face, &code, 1, &index))) return 0;
    DWRITE_GLYPH_RUN run = {font->face, (FLOAT)pixels, 1, &index, NULL, NULL, FALSE, 0};
    IDWriteGlyphRunAnalysis *analysis = NULL;
    HRESULT hr = IDWriteFactory_CreateGlyphRunAnalysis(font->factory, &run, 1, NULL,
        DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL, 0, 0, &analysis);
    if (FAILED(hr)) return 0;
    RECT bounds = {0};
    hr = IDWriteGlyphRunAnalysis_GetAlphaTextureBounds(analysis, DWRITE_TEXTURE_CLEARTYPE_3x1, &bounds);
    out->left = bounds.left; out->top = bounds.top;
    out->width = bounds.right - bounds.left; out->height = bounds.bottom - bounds.top;
    if (FAILED(hr) || out->width < 0 || out->height < 0 || out->width > 256 || out->height > 256) {
        IDWriteGlyphRunAnalysis_Release(analysis); return 0;
    }
    int count = out->width * out->height;
    if (count) {
        BYTE *coverage = malloc((size_t)count * 3);
        if (!coverage) { IDWriteGlyphRunAnalysis_Release(analysis); return 0; }
        hr = IDWriteGlyphRunAnalysis_CreateAlphaTexture(analysis, DWRITE_TEXTURE_CLEARTYPE_3x1,
            &bounds, coverage, count * 3);
        if (SUCCEEDED(hr)) for (int i = 0; i < count; ++i)
            alpha[i] = ((unsigned)coverage[i*3] + coverage[i*3+1] + coverage[i*3+2] + 1) / 3;
        free(coverage);
    }
    IDWriteGlyphRunAnalysis_Release(analysis);
    return SUCCEEDED(hr);
}
