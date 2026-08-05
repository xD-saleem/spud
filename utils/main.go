package main

import (
	"encoding/json"
	"os"
)

func main() {
	files := []string{
		"../test.json",
	}

	var result []json.RawMessage

	for _, file := range files {
		data, err := os.ReadFile(file)
		if err != nil {
			panic(err)
		}

		result = append(result, json.RawMessage(data))
	}

	output, err := json.MarshalIndent(result, "", "  ")
	if err != nil {
		panic(err)
	}

	err = os.WriteFile("combined.json", output, 0644)
	if err != nil {
		panic(err)
	}
}
