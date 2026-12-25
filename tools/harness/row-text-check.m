// From the SDK root:
// clang -O2 -fobjc-arc -framework Cocoa -framework CoreText tools/harness/row-text-check.m -o /tmp/wui-row-check
#define WUI_VIEW 1
#define WUI_VECTOR 1
#include "../../native/mac/raster.h"

static Draw label(NSString *s, float pointSize) {
    return (Draw){.op = 2, .x = 3, .y = 3.25, .w = 1e6f, .h = pointSize + 6,
                  .size = pointSize, .color = 0x242640, .text = (const uint8_t *)s.UTF8String,
                  .len = [s lengthOfBytesUsingEncoding:NSUTF8StringEncoding],
                  .head = -1, .anchor = -1};
}

static void require(BOOL ok, NSString *s) {
    if (!ok) {
        fprintf(stderr, "Row text check failed: %s\n", s.UTF8String);
        exit(1);
    }
}

static void checkWidths(void) {
    beginTextFrame();
    for (NSString *s in @[@"", @"A", @"编号 15 项目", @"e\u0301", @"👩‍💻", @"مرحبا", @"第一行\n第二行"]) {
        Draw d = label(s, 14);
        d.op = 7;
        WUIShapedLines *text = shape(&d);
        id line = text.single ?: text.lines.firstObject;
        float expected = line && line != NSNull.null
                             ? CTLineGetTypographicBounds((__bridge CTLineRef)line, NULL, NULL, NULL)
                             : 0;
        widthOf(&d);
        require(d.cx == expected, s);
        d.op = 6;
        raster(&(Canvas){0}, &d, text);
        require(d.height == (text.single ? 1 : text.lines.count) * d.h, s);
    }
    finishTextFrame();
    trimTextCache();
}

static void compareRows(int scale) {
    CGRect bounds = CGRectMake(0, 0, 820, 45);
    CGColorSpaceRef colors = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef c = CGBitmapContextCreate(NULL, 820 * scale, 45 * scale, 8, 0, colors,
                                kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
    CGColorSpaceRelease(colors);
    require(c != NULL, @"bitmap");
    CGContextTranslateCTM(c, 0, 45 * scale);
    CGContextScaleCTM(c, scale, -scale);
    Canvas canvas = {.ctx = c, .scale = scale, .minY = -10000, .maxY = 10000};
    size_t bytes = CGBitmapContextGetBytesPerRow(c) * CGBitmapContextGetHeight(c);
    void *reference = malloc(bytes);
    require(reference != NULL, @"reference");
    unsigned compared = 0;
    for (NSString *prefix in @[@"笔记", @"三", @"Project", @"LT.", @"库存 A", @"A   B"]) {
        for (NSString *suffix in @[@"当前版本", @"·   图纸 / Preview", @"WW . 1", @"  任务 2026"]) {
            for (int size = 11; size <= 23; size += 3) {
                trimTextCache();
                for (NSString *number in @[@"00", @"11", @"91", @"00427", @"1234567890"]) {
                    @autoreleasepool {
                        NSString *s = [NSString stringWithFormat:@"%@  %@  %@", prefix, number, suffix];
                        Draw d = label(s, size);
                        beginTextFrame();
                        fill(c, bounds, 0xf5f6fa, 0);
                        raster(&canvas, &d, nil);
                        memcpy(reference, CGBitmapContextGetData(c), bytes);
                        fill(c, bounds, 0xf5f6fa, 0);
                        rasterizingRow = YES;
                        // First occurrence can deliberately use a full line.
                        BOOL drew = drawNumberedRow(&canvas, &d) || drawNumberedRow(&canvas, &d);
                        require(drew && memcmp(reference, CGBitmapContextGetData(c), bytes) == 0, s);
                        rasterizingRow = NO;
                        finishTextFrame();
                        compared++;
                    }
                }
            }
        }
    }
    beginTextFrame();
    rasterizingRow = YES;
    for (NSString *s in @[@"任务 45 复杂👩‍💻", @"条目 12 e\u0301", @"方向 42 مرحبا",
                          @"换行 42 文本\n正文", @"类别 12A 不分割", @"没有独立编号"]) {
        Draw d = label(s, 14);
        require(!drawNumberedRow(&canvas, &d) && !drawNumberedRow(&canvas, &d), s);
    }
    Draw d = label(@"标签 12 组合输入", 14);
    d.head = d.anchor = 2;
    require(!drawNumberedRow(&canvas, &d) && !drawNumberedRow(&canvas, &d), @"selection");
    d.head = d.anchor = -1;
    CGContextClipToRect(c, CGRectInset(bounds, 11, 0));
    require(!drawNumberedRow(&canvas, &d) && !drawNumberedRow(&canvas, &d), @"input clip");
    rasterizingRow = NO;
    finishTextFrame();
    trimTextCache();
    free(reference);
    CGContextRelease(c);
    printf("OK %dx: %u exact row comparisons and fallback checks\n", scale, compared);
}

int main(void) {
    @autoreleasepool {
        checkWidths();
        compareRows(1);
        compareRows(2);
    }
}
