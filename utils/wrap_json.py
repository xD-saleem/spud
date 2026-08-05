from pathlib import Path
import shutil

input_file = Path("test.json")
output_file = Path("output.json")
key = input_file.stem

with input_file.open("rb") as src, output_file.open("wb") as dst:
    dst.write(b'{"')
    dst.write(key.encode("utf-8"))
    dst.write(b'":')

    shutil.copyfileobj(src, dst, length=1024 * 1024)

    dst.write(b"}")

print(f"Saved to {output_file}")
