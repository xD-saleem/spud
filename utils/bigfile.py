import json
import os

def generate_huge_json(filename, target_gb):
    target_bytes = target_gb * 1024 * 1024 * 1024
    current_size = 0
    record_count = 0

    # Template for a single record (~250 bytes)
    template = {
        "id": 0,
        "name": "Test User",
        "email": "user@example.com",
        "active": True,
        "tags": ["benchmarking", "large-file", "python-script"],
        "metadata": {
            "version": "1.0",
            "description": "This is a dummy record used to fill up space for testing high-volume JSON parsing."
        }
    }

    print(f"Starting: Generating {target_gb}GB to {filename}...")

    with open(filename, 'w') as f:
        f.write("[\n")  # Start JSON array
        while current_size < target_bytes:
            template["id"] = record_count
            json_record = json.dumps(template)

            # Add a comma for all records except the first
            if record_count > 0:
                f.write(",\n")
                current_size += 2 # for ',\n'

            f.write(json_record)
            current_size += len(json_record)
            record_count += 1

            # Status update every 1GB
            if record_count % 1000000 == 0:
                print(f"Progress: ~{current_size / (1024**3):.2f} GB written...")
        f.write("\n]")  # End JSON array
    print(f"Done! Final size: {os.path.getsize(filename) / (1024**3):.2f} GB")

# WARNING: Ensure you have 10GB of free disk space before running this.
generate_huge_json("massive_data.json", 10)
