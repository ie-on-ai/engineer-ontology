# The image of `ea mcp`, the MCP server (read-only unless started with --decide), with the casebook and the guides inside.
#
# The build context is not this repository but a folder with amd64/ and arm64/, each a Linux release
# archive unpacked without its top folder; .github/workflows/mcp-registry.yml makes it. The programs
# are linked statically, so the image needs nothing else.
#
# To ask about a folder of your own, mount it and start the server on it:
#     docker run -i --rm -v /absolute/path/to/casebook:/data:ro ghcr.io/ie-on-ai/engineer-ontology:<version> --root /data
FROM scratch
ARG TARGETARCH
# The MCP Registry reads this label to see that the image belongs to the server in server.json.
LABEL io.modelcontextprotocol.server.name="io.github.ie-on-ai/engineer-ontology"
LABEL org.opencontainers.image.source="https://github.com/ie-on-ai/engineer-ontology"
COPY ${TARGETARCH}/ /app/
# The casebook inside is the default; `--root` after the image name takes its place.
ENV EA_ROOT=/app/workbench
ENTRYPOINT ["/app/ea", "mcp"]
