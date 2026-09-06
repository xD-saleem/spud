#include "setClipboard.hpp"

#include <QClipboard>
#include <QGuiApplication>

void set_clipboard_text(const QString& text) {
  QGuiApplication::clipboard()->setText(text);
}
