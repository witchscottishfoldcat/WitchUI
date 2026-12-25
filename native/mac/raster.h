#pragma once
#include "../draw.h"
#import <Cocoa/Cocoa.h>
#import <CoreText/CoreText.h>
// These caches are private to the window's drawing thread. Font and
// palette objects recur across blocks even when line breaks differ.
static NSColor *rgb(unsigned c) {
    static unsigned keys[64];
    static NSColor *values[64];
    unsigned idx = (c ^ (c >> 6) ^ (c >> 12)) & 63;
    if (values[idx] && keys[idx] == c)
        return values[idx];
    keys[idx] = c;
    return values[idx] = [NSColor colorWithSRGBRed:((c >> 16) & 255) / 255.
                                             green:((c >> 8) & 255) / 255.
                                              blue:(c & 255) / 255.
                                             alpha:1];
}
static NSFont *font(float size, unsigned flags) {
    static NSFont *fonts[32];
    static unsigned traits[32];
    static float sizes[32];
    flags &= 7;
    unsigned i = ((unsigned)(size * 3) + flags * 7) % 32;
    if (fonts[i] && traits[i] == flags && sizes[i] == size)
        return fonts[i];
    NSFontWeight w = (flags & 1) ? NSFontWeightSemibold : NSFontWeightRegular;
    NSFont *f = flags & 4 ? [NSFont monospacedSystemFontOfSize:size weight:w]
                          : [NSFont systemFontOfSize:size weight:w];
    if ((flags & 4) && !(flags & 1))
        f = [NSFont fontWithName:@"Menlo" size:size] ?: f;
    if (flags & 2) {
        CTFontRef italic = CTFontCreateCopyWithSymbolicTraits(
            (__bridge CTFontRef)f, 0, NULL, kCTFontItalicTrait, kCTFontItalicTrait);
        if (italic)
            f = CFBridgingRelease(italic);
    }
    sizes[i] = size;
    traits[i] = flags;
    return fonts[i] = f;
}
static void fill(CGContextRef c, CGRect r, unsigned color, float radius) {
    CGContextSetRGBFillColor(c, ((color >> 16) & 255) / 255., ((color >> 8) & 255) / 255.,
                             (color & 255) / 255., 1);
    if (radius > 0) {
        CGPathRef p = CGPathCreateWithRoundedRect(r, radius, radius, NULL);
        CGContextAddPath(c, p);
        CGContextFillPath(c);
        CGPathRelease(p);
    } else
        CGContextFillRect(c, r);
}
typedef struct {
    CGContextRef ctx;
    BOOL focused;
    CGFloat minY, maxY;
    CGFloat scale;
    CGImageRef (*fallback)(CGFloat, CGFloat, CGFloat);
#ifdef WUI_VECTOR
    void *planes;
    int (*compose)(void *,const void *);
#endif
} Canvas;

// Positions, cursor, selection and hover are transient; only cache shaped lines.
// A key includes exact bytes and all run/metric data, never a row number.
@interface WUIShapedLines : NSObject
@property(nonatomic, strong) NSData *identity;
// The common one-line case needs neither an array pair nor boxed end offsets.
@property(nonatomic, strong) id single;
// Store the advance already computed during shaping. A multiline layout
// gets its count from lines, so this replaces the previous count field.
@property(nonatomic) CGFloat singleWidth;
@property(nonatomic, strong) NSMutableArray *lines;
@property(nonatomic, strong) NSMutableArray<NSNumber *> *ends;
@property(nonatomic, strong) NSString *str;
@property(nonatomic) CGFloat ascender, descender;
@end
@implementation WUIShapedLines
@end
// Only retain text used in the last committed viewport. A fixed-size FIFO
// can evict the first cell of a table before the next frame reaches it.
// Two generations, bounded and confined to the main window thread. Hashes
// only select a bucket. Exact byte comparisons protect against collisions.
typedef struct {
    __strong WUIShapedLines *slot[512];
    unsigned used[256], count;
    size_t cost;
} TextCache;
static TextCache aCache, bCache;
static TextCache *committed = &aCache, *building = &bCache;
static BOOL recording;
#if defined(WUI_VIEW) && defined(WUI_VECTOR)
// A row plane already holds its pixels. Avoid retaining a second copy of its
// layout until a label recurs. Fingerprints only control admission: an early
// admission on collision cannot bypass the full byte comparison in shape().
static BOOL rasterizingRow;
static uint32_t recentLabels[128];
static BOOL recurringLabel(unsigned hash) {
    unsigned slot = hash % 128;
    unsigned previous = recentLabels[slot];
    recentLabels[slot] = hash;
    return previous == hash;
}
#endif
// Account for application-owned payloads plus a conservative charge for shaped
// runs. Core Text's opaque internal allocations are not a hard byte limit.
static size_t textBudget = 128 * 1024;
static void dropText(TextCache *cache) {
    for (unsigned i = 0; i < cache->count; i++)
        cache->slot[cache->used[i]] = nil;
    cache->count = 0;
    cache->cost = 0;
}
static void trimTextCache(void) {
    if (!recording) {
        dropText(committed);
        dropText(building);
#if defined(WUI_VIEW) && defined(WUI_VECTOR)
        memset(recentLabels, 0, sizeof(recentLabels));
#endif
    }
}
static void beginTextFrame(void) {
#if defined(WUI_VIEW) && defined(WUI_VECTOR)
    rasterizingRow = NO;
#endif
    recording = YES;
}
static void finishTextFrame(void) {
#ifdef WUI_VIEW
    // A small edit or a row can affect several labels. Rotating every 24 lines
    // discarded both generations before common labels reappeared. Allow
    // more short lines without raising the byte threshold or cache capacity.
    if (building->count < 96 && building->cost < textBudget / 2) {
        recording = NO;
        return;
    }
#endif
    // The old frame is no longer queried. Drop its unreferenced lines now,
    // before any new backing images are allocated.
    dropText(committed);
    TextCache *tmp = committed;
    committed = building;
    building = tmp;
    recording = NO;
}
// Reuse the system-selected fallback of uniform Han runs. Mixed-script,
// marked, emoji, variation-sequence and non-BMP text stays with Core Text.
static void applyFallback(NSMutableAttributedString *a, NSFont *f) {
    NSUInteger n = a.length;
    if (n < 4 || n > 512)
        return;
    UniChar chars[512];
    CGGlyph glyphs[512];
    [a.string getCharacters:chars range:NSMakeRange(0, n)];
    for (NSUInteger k = 0; k < n; k++)
        if (chars[k] >= 0xd800 || chars[k] == 0x200d)
            return;
    static NSFont *base[8], *resolved[8];
    static unsigned index;
    for (NSUInteger start = 0; start < n;) {
        if (chars[start] < 0x4e00 || chars[start] > 0x9fff) {
            start++;
            continue;
        }
        NSUInteger end = start + 1;
        while (end < n && ((chars[end] >= 0x4e00 && chars[end] <= 0x9fff) || chars[end] == 0x3002 ||
                           chars[end] == 0xff0c || chars[end] == 0x3001))
            end++;
#ifdef WUI_VIEW
        // Short Han words interleaved with IDs are common in lists. Resolve
        // them before shaping too, keeping isolated glyphs on the system path.
        if (end - start >= 2) {
#else
        if (end - start >= 4) {
#endif
            NSFont *fallback = nil;
            for (int j = 0; j < 8; j++)
                if (base[j] == f) {
                    fallback = resolved[j];
                    break;
                }
            if (!fallback) {
                fallback = CFBridgingRelease(
                    CTFontCreateForString((__bridge CTFontRef)f, CFSTR("文"), CFRangeMake(0, 1)));
                if (fallback) {
                    index = (index + 1) % 8;
                    base[index] = f;
                    resolved[index] = fallback;
                }
            }
            if (fallback && CTFontGetGlyphsForCharacters((__bridge CTFontRef)fallback,
                                                         chars + start, glyphs, end - start))
                [a addAttribute:NSFontAttributeName
                          value:fallback
                          range:NSMakeRange(start, end - start)];
        }
        start = end;
    }
}
static WUIShapedLines *shape(Draw *d) {
    struct {
        uint32_t flags, color;
        float size, w;
        size_t len;
    } key = {d->flags, d->color, d->size, d->w, d->len};
    size_t runBytes = d->count * sizeof(WuiStyle), total = sizeof(key) + d->len + runBytes;
    size_t charge = 384 + total + 12 * d->len + 96 * d->count;
    BOOL admit = recording && building->count < 256 &&
                 building->cost + charge <= textBudget;
    unsigned hash = (unsigned)(d->len * 101 + d->count * 17 + d->flags * 7 + d->color);
    for (size_t i = 0; i < MIN(d->len, 16); i++)
        hash = hash * 33 + d->text[i];
    unsigned bucket = hash % 512, available = 512;
    for (int pass = recording ? 0 : 1; pass < 2; pass++) {
        TextCache *cache = pass ? committed : building;
        for (int k = 0; k < 512; k++) {
            unsigned idx = (bucket + k) % 512;
            WUIShapedLines *candidate = cache->slot[idx];
            if (!candidate) {
                if (!pass)
                    available = idx;
                break;
            }
            NSData *idData = candidate.identity;
            if (idData.length != total)
                continue;
            const uint8_t *p = idData.bytes;
            if (memcmp(p, &key, sizeof(key)) ||
                (d->len && memcmp(p + sizeof(key), d->text, d->len)) ||
                (runBytes && memcmp(p + sizeof(key) + d->len, d->styles, runBytes)))
                continue;
            if (pass && admit && available < 512) {
                building->used[building->count++] = available;
                building->slot[available] = candidate;
                building->cost += charge;
            }
            return candidate;
        }
    }
#if defined(WUI_VIEW) && defined(WUI_VECTOR)
    if (admit && rasterizingRow && d->op == 2 && d->head < 0 && !d->count)
        admit = recurringLabel(hash);
#endif
    WUIShapedLines *layout;
    layout = [WUIShapedLines new];
    NSString *str = [[NSString alloc] initWithBytes:d->text
                                             length:d->len
                                           encoding:NSUTF8StringEncoding];
    NSUInteger len = str.length;
    NSFont *f = font(d->size, d->flags);
    NSColor *color = rgb(d->color);
    id ink = color;
#if defined(WUI_VIEW) && defined(WUI_VECTOR)
    // A measurement and a plain draw share the same resolved Core Text ink.
    if ((d->op == 2 || d->op == 7) && !d->count && d->head < 0 && !d->flags)
        ink = (__bridge id)color.CGColor;
#endif
    NSMutableAttributedString *a = [[NSMutableAttributedString alloc]
        initWithString:str
            attributes:@{NSFontAttributeName : f, NSForegroundColorAttributeName : ink}];
    for (size_t i = 0; i < d->count; i++) {
        WuiStyle t = d->styles[i];
        if (t.b > len || t.b <= t.a)
            continue;
        NSRange r = NSMakeRange(t.a, t.b - t.a);
        if (t.flags & 16)
            [a addAttribute:NSStrikethroughStyleAttributeName value:@1 range:r];
        if (t.flags & (7 | 768)) {
            CGFloat scale = t.flags & 768 ? 0.72 : t.flags & 4 ? 0.875 : 1.;
            [a addAttribute:NSFontAttributeName
                      value:font(d->size * scale, d->flags | t.flags)
                      range:r];
            if (t.flags & 768)
                [a addAttribute:NSBaselineOffsetAttributeName
                          value:@((t.flags & 256 ? 0.34 : -0.18) * d->size)
                          range:r];
        }
        if (t.color || (t.flags & 4))
            [a addAttribute:NSForegroundColorAttributeName value:rgb(t.color ?: 0xc73f3a) range:r];
    }
    if (!d->flags && !d->count)
        applyFallback(a, f);
    // Most short labels and paragraphs fit on one line. Core Text reports
    // its actual advance, so a possible wrap uses the original typesetter.
    CTLineRef single = NULL;
    CGFloat singleWidth = 0;
    if (len > 0 && len <= 256 && !memchr(d->text, '\n', d->len)) {
        single = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)a);
        singleWidth = CTLineGetTypographicBounds(single, NULL, NULL, NULL);
        if (singleWidth > d->w) {
            CFRelease(single);
            single = NULL;
        }
    }
    CTTypesetterRef ts =
        single ? NULL : CTTypesetterCreateWithAttributedString((__bridge CFAttributedStringRef)a);

    layout.str = str;
    layout.ascender = f.ascender;
    layout.descender = f.descender;
    if (single) {
        layout.single = CFBridgingRelease(single);
        layout.singleWidth = singleWidth;
    } else {
        layout.lines = [NSMutableArray array];
        layout.ends = [NSMutableArray array];
        NSUInteger start = 0;
        for (;;) {
            NSUInteger n = start < len ? CTTypesetterSuggestLineBreak(ts, start, MAX(1, d->w)) : 0;
            if (!n && start < len)
                n = [str rangeOfComposedCharacterSequenceAtIndex:start].length;
            NSUInteger end = start + n;
            BOOL newline = n > 0 && [str characterAtIndex:end - 1] == '\n';
            NSUInteger stop = end - newline;
            id line = stop > start ? CFBridgingRelease(CTTypesetterCreateLine(
                                         ts, CFRangeMake(start, stop - start)))
                                   : NSNull.null;
            [layout.lines addObject:line];
            [layout.ends addObject:@(end)];
            start = end;
            if (start >= len && !newline)
                break;
        }
        CFRelease(ts);
    }
    if (admit && available < 512) {
        NSMutableData *tag = [NSMutableData dataWithLength:total];
        uint8_t *p = tag.mutableBytes;
        memcpy(p, &key, sizeof(key));
        if (d->len)
            memcpy(p + sizeof(key), d->text, d->len);
        if (runBytes)
            memcpy(p + sizeof(key) + d->len, d->styles, runBytes);
        layout.identity = tag;
        building->used[building->count++] = available;
        building->slot[available] = layout;
        building->cost += charge;
    }
    return layout;
}
#if defined(WUI_VIEW) && defined(WUI_VECTOR)
// Reuse the text on either side of a space-delimited decimal field. Keep
// all whitespace and fractional advances. Full-width, single-line row labels
// only: fields have an inset clip, and complex text needs the entire line.
static BOOL drawNumberedRow(Canvas *v, Draw *d) {
    if (!rasterizingRow || !v->ctx || d->op != 2 || d->w != 1e6f || d->flags || d->count ||
        d->anchor >= 0 || d->head >= 0 || !d->text || d->len < 12 || d->len > 256 ||
        !memchr(d->text, ' ', d->len))
        return NO;
    const uint8_t *s = d->text;
    size_t n = d->len, first = 0, last = 0;
    for (size_t i = 0; i < n;) {
        uint8_t b = s[i];
        if (!last && i && s[i - 1] == ' ' && b >= '0' && b <= '9') {
            size_t j = i + 1;
            while (j < n && s[j] >= '0' && s[j] <= '9')
                j++;
            if (j - i >= 2 && j < n && s[j] == ' ') {
                first = i;
                last = j;
            }
            i = j;
        } else if (b >= 0x20 && b < 0x7f) {
            i++;
        } else if (b >= 0xe4 && b <= 0xe9 && i + 2 < n && (b != 0xe4 || s[i + 1] >= 0xb8)) {
            i += 3; // U+4E00..U+9FFF in the borrowed UTF-8 string.
        } else if (b == 0xc2 && i + 1 < n && s[i + 1] == 0xb7) {
            i += 2; // Middle dot.
        } else {
            return NO;
        }
    }
    if (!last)
        return NO;
    CGContextRef c = v->ctx;
    CGRect clip = CGContextGetClipBoundingBox(c);
    if (CGRectGetWidth(clip) * v->scale < CGBitmapContextGetWidth(c) - 0.5)
        return NO;
    // A unique sentence costs less to shape in one pass. Reuse the admission
    // filter to detect recurring surrounding text without retaining strings.
    unsigned pattern = (unsigned)first;
    for (size_t i = 0; i < first; i++)
        pattern = pattern * 33 + s[i];
    for (size_t i = last; i < n; i++)
        pattern = pattern * 33 + s[i];
    if (!recurringLabel(pattern))
        return NO;
    const size_t cuts[] = {0, first, last, n};
    WUIShapedLines *parts[3];
    CGFloat x[3], advance = 0;
    for (unsigned i = 0; i < 3; i++) {
        Draw part = *d;
        part.text = s + cuts[i];
        part.len = cuts[i + 1] - cuts[i];
        parts[i] = shape(&part);
        if (!parts[i].single)
            return NO;
        x[i] = advance;
        advance += parts[i].singleWidth;
    }
    // Nothing has been emitted yet, so fallback cannot leave partial text.
    if (!isfinite(advance) || advance > d->w)
        return NO;
    CGFloat ascent = parts[0].ascender, descent = parts[0].descender;
    CGContextSaveGState(c);
    CGContextSetTextMatrix(c, CGAffineTransformIdentity);
    CGContextTranslateCTM(c, d->x, round(d->y + (d->h - ascent + descent) / 2 + ascent));
    CGContextScaleCTM(c, 1, -1);
    for (unsigned i = 0; i < 3; i++) {
        CGContextSetTextPosition(c, x[i], 0);
        CTLineDraw((__bridge CTLineRef)parts[i].single, c);
    }
    CGContextRestoreGState(c);
    d->cx = d->x;
    d->cy = d->y;
    d->height = d->h;
    d->hit = 0;
    return YES;
}
#endif
static void raster(void *ptr, Draw *d, WUIShapedLines *cached) {
    Canvas *v = ptr;
    CGContextRef c = v->ctx;
    CGRect box = CGRectMake(d->x, d->y, d->w, d->h);
    if (d->op != 2 && d->op != 6) {
        if (!c)
            return;
        switch (d->op) {
        case 8:
        case 1:
            fill(c, box, d->color, d->size);
            break;
        case 3:
            CGContextSaveGState(c);
            CGContextTranslateCTM(c, d->x, d->y + d->h);
            CGContextScaleCTM(c, 1, -1);
            if (d->text) {
                CGDataProviderRef src =
                    CGDataProviderCreateWithData(NULL, d->text, d->len * d->flags * 4, NULL);
                CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
                CGImageRef image =
                    CGImageCreate(d->len, d->flags, 8, 32, d->len * 4, cs,
                                  kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst, src,
                                  NULL, true, kCGRenderingIntentDefault);
                CGContextDrawImage(c, CGRectMake(0, 0, d->w, d->h), image);
                CGImageRelease(image);
                CGColorSpaceRelease(cs);
                CGDataProviderRelease(src);
            } else if (v->fallback)
                CGContextDrawImage(c, CGRectMake(0, 0, d->w, d->h),
                                   v->fallback(d->w, d->h, v->scale));
            CGContextRestoreGState(c);
            break;
        case 4:
            CGContextSaveGState(c);
            CGContextClipToRect(c, box);
            break;
        case 5:
            CGContextRestoreGState(c);
            break;
        }
        return;
    }
    if (d->op == 6)
        c = NULL;

#if defined(WUI_VIEW) && defined(WUI_VECTOR)
    if (!cached && drawNumberedRow(v, d))
        return;
#endif
    WUIShapedLines *layout = cached ?: shape(d);
    CGFloat ascender = layout.ascender, descender = layout.descender;
    NSString *str = layout.str;
    NSUInteger len = str.length;
    id single = layout.single;
    NSUInteger count = single ? 1 : layout.lines.count;
    d->height = count * d->h;
    if (d->op == 6)
        return;
    NSUInteger start = 0;
    float y = d->y;
    d->cx = d->x;
    d->cy = y;
    d->hit = 0;
    for (NSUInteger j = 0; j < count; j++) {
        NSUInteger end = single ? len : layout.ends[j].unsignedIntegerValue;
        BOOL newline = !single && end > start && [str characterAtIndex:end - 1] == '\n';
        NSUInteger stop = end - newline;
        id obj = single ?: layout.lines[j];
        CTLineRef line = obj == NSNull.null ? NULL : (__bridge CTLineRef)obj;
        if (!c && d->my >= y) {
            CFIndex h =
                line ? CTLineGetStringIndexForPosition(line, CGPointMake(d->mx - d->x, 0)) : start;
            d->hit = MAX((int)start, MIN((int)stop, (int)h));
        }
        BOOL caret = d->head >= (int)start && d->head <= (int)stop;
        if (caret) {
            d->cx = d->x + (line ? CTLineGetOffsetForStringIndex(line, d->head, NULL) : 0);
            d->cy = y;
        }
        if (c && y + d->h + 5 >= v->minY && y - 5 <= v->maxY) {
            for (int i = -1; i < (int)d->count; i++) {
                int l, r;
                unsigned flags = 0;
                if (i < 0) {
                    l = MIN(d->anchor, d->head);
                    r = MAX(d->anchor, d->head);
                } else {
                    WuiStyle t = d->styles[i];
                    l = t.a;
                    r = t.b;
                    flags = t.flags;
                    if (!(flags & (4 | 8 | 16 | 32)))
                        continue;
                }
                l = MAX(l, (int)start);
                r = MIN(r, (int)stop);
                if (l < r && line) {
                    float x0 = CTLineGetOffsetForStringIndex(line, l, NULL),
                          x1 = CTLineGetOffsetForStringIndex(line, r, NULL);
                    if (flags & 16)
                        fill(c, CGRectMake(d->x + MIN(x0, x1), y + d->h / 2, fabs(x1 - x0), 1),
                             0x475851, 0);
                    if (i >= 0 && !(flags & (4 | 8 | 32)))
                        continue;
                    BOOL mark = (flags & 32) != 0;
                    fill(c,
                         CGRectMake(d->x + MIN(x0, x1), y + (mark ? d->h - 2 : 1), fabs(x1 - x0),
                                    mark ? 1 : d->h - 2),
                         i < 0       ? 0xc7e7fb
                         : mark      ? 0x157665
                         : flags & 8 ? 0xfaf3e3
                                     : 0xf4f3f1,
                         0);
                }
            }
            if (line) {
                CGContextSaveGState(c);
                CGContextSetTextMatrix(c, CGAffineTransformIdentity);
                CGContextTranslateCTM(
                    c, d->x, round(y + (d->h - ascender + descender) / 2 + ascender));
                CGContextScaleCTM(c, 1, -1);
                CGContextSetTextPosition(c, 0, 0);
                CTLineDraw(line, c);
                CGContextRestoreGState(c);
                if (d->flags & (16 | 32))
                    fill(c,
                         CGRectMake(d->x, y + (d->flags & 32 ? d->h - 2 : d->h / 2),
                                    CTLineGetTypographicBounds(line, NULL, NULL, NULL), 1),
                         0x818782, 0);
            }
            if (v->focused && caret && d->head == d->anchor &&
                (d->head < (int)stop || newline || end == len))
                fill(c, CGRectMake(round(d->cx), y + 2, 1.5, d->h - 4), 0x196bba, 0);
        }

        y += d->h;
        start = end;
        if (end >= len && !newline)
            break;
    }
    d->height = y - d->y;
}
static void widthOf(Draw *d) {
    WUIShapedLines *t = shape(d);
    if (t.single) {
        d->cx = t.singleWidth;
        return;
    }
    id l = t.lines.firstObject;
    d->cx = l && l != NSNull.null
                ? CTLineGetTypographicBounds((__bridge CTLineRef)l, NULL, NULL, NULL)
                : 0;
}
