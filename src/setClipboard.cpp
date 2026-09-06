#include "setClipboard.hpp"

#include <QClipboard>
#include <QGuiApplication>
#include <iostream>

void set_clipboard_text(const QString &text) {
  std::cout << text << "\n";
  // QGuiApplication::clipboard()->setText(text);
}
