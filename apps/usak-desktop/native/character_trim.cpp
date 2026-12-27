// Karakter PNG'lerinin saydam kenar boşluklarını kırparak görsel boyutlarını
// eşitlemek için içerik sınır kutusunu hesaplar. QImage yalnızca QtGui'ye
// bağlıdır; yeni sistem paketi gerektirmez.
#include <QImage>
#include <QString>

extern "C" int usak_image_trim_rect(const char *path, int *x, int *y, int *width, int *height)
{
    if (!path || !x || !y || !width || !height) {
        return 0;
    }
    const QImage source(QString::fromUtf8(path));
    if (source.isNull() || source.width() <= 0 || source.height() <= 0) {
        return 0;
    }
    const QImage image = source.convertToFormat(QImage::Format_ARGB32);
    if (image.isNull()) {
        return 0;
    }

    int minX = image.width();
    int minY = image.height();
    int maxX = -1;
    int maxY = -1;
    // Saydam olmayan (alpha > 8) piksellerin sınır kutusu; kenar yumuşatma
    // halkalarının görünmez kabul edilmesi için düşük eşik kullanılır.
    for (int row = 0; row < image.height(); ++row) {
        const QRgb *line = reinterpret_cast<const QRgb *>(image.constScanLine(row));
        for (int column = 0; column < image.width(); ++column) {
            if (qAlpha(line[column]) > 8) {
                if (column < minX) {
                    minX = column;
                }
                if (column > maxX) {
                    maxX = column;
                }
                if (row < minY) {
                    minY = row;
                }
                if (row > maxY) {
                    maxY = row;
                }
            }
        }
    }

    if (maxX < minX || maxY < minY) {
        // Tamamen saydam ya da bozuk içerik: tüm görseli kullan.
        *x = 0;
        *y = 0;
        *width = image.width();
        *height = image.height();
        return 1;
    }

    const int boxWidth = maxX - minX + 1;
    const int boxHeight = maxY - minY + 1;
    // Aşırı küçük bir kutu (tek parlak piksel vb.) görseli kaybetmesin diye
    // görselin en az %20'sini kapsamayan sonuçları tam görsele genişlet.
    if (boxWidth < image.width() / 5 || boxHeight < image.height() / 5) {
        *x = 0;
        *y = 0;
        *width = image.width();
        *height = image.height();
        return 1;
    }

    *x = minX;
    *y = minY;
    *width = boxWidth;
    *height = boxHeight;
    return 1;
}
