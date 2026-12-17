using System.Buffers;
using System.Text;
using System.Text.Json;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

/// The protocol response for a request that threw. Install failures carry a code and the
/// details the app shows under "error details"; other errors keep their message.
public static class EngineErrorJson
{
    public static string Write(Exception error)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var w = new Utf8JsonWriter(buffer))
        {
            w.WriteStartObject();
            w.WriteBoolean("ok", false);
            w.WriteBoolean("detected", false);
            switch (error)
            {
                case InstallFailure failure:
                    w.WriteString("error", failure.Message);
                    w.WriteString("errorCode", failure.Code);
                    if (failure.Path is not null)
                        w.WriteString("errorPath", failure.Path);
                    w.WriteString("errorDetail", Describe(failure.InnerException ?? failure));
                    if (failure.RolledBack is { } rolledBack)
                        w.WriteBoolean("rolledBack", rolledBack);
                    if (failure.Drive is not null)
                        w.WriteString("drive", failure.Drive);
                    if (failure.FreeBytes is { } free)
                        w.WriteNumber("freeBytes", free);
                    if (failure.RequiredBytes is { } required)
                        w.WriteNumber("requiredBytes", required);
                    break;
                case InvalidOperationException { Message: InstallFailureCode.GameRunning }:
                    w.WriteString("error", InstallFailureCode.GameRunning);
                    w.WriteString("errorCode", InstallFailureCode.GameRunning);
                    break;
                default:
                    w.WriteString("error", error.Message);
                    w.WriteString("errorDetail", Describe(error));
                    break;
            }
            w.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private static string Describe(Exception error) =>
        error is InstallFailure ? error.Message : $"{error.GetType().Name}: {error.Message}";
}
