# FEAR Language Support for VS Code

Adds syntax highlighting for FEAR textual IR files.

## Supported file extensions

- `.fear`
- `.ftm`

## Development

Open this directory in VS Code and start an Extension Development Host with **Run > Start Debugging** or:

```sh
code --extensionDevelopmentPath=/absolute/path/to/fear/vscode/fear-vscode
```

## Validation

Run the repository validation script:

```sh
python3 vscode/fear-vscode/tests/validate_extension.py
```
