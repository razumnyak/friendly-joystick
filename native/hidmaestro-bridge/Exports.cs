using System.Runtime.InteropServices;
using System.Runtime.CompilerServices;
using System.Text;
using HIDMaestro;

// ABI v3. The Rust worker is the sole caller, on its own main thread.
// No managed objects, bools or exceptions cross the native boundary.
internal static class Exports
{
    private static HMContext? context;
    private static readonly HMController?[] pads = new HMController?[4];
    private static string error = "";
    // Atomic latest packet per slot; no SDK objects or locks cross the FFI boundary.
    private static readonly int[] feedback = new int[4];
    private static void OnOutput(int slot, HMOutputPacket packet)
    {
        if ((int)packet.Source != 2 || packet.ReportId != 0 || packet.Data.Length != 5) return;
        var data = packet.Data.Span;
        // XUSB vibration: command 0, size 8 (some companion builds report 0), reserved 0.
        // Ignore LED/config commands; preserve explicit zero vibration.
        if (data[0] != 0 || (data[1] != 0 && data[1] != 8) || data[4] != 0) return;
        int packed = (data[2] * 257) | ((data[3] * 257) << 16);
        System.Threading.Interlocked.Exchange(ref feedback[slot], packed);
    }

    [UnmanagedCallersOnly(EntryPoint = "pj_hm_feedback", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static uint Feedback(uint index) => index < 4 ? unchecked((uint)System.Threading.Volatile.Read(ref feedback[(int)index])) : 0;


    [UnmanagedCallersOnly(EntryPoint = "pj_hm_clear_feedback", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static void ClearFeedback()
    {
        for (int i = 0; i < feedback.Length; ++i) System.Threading.Interlocked.Exchange(ref feedback[i], 0);
    }

    [UnmanagedCallersOnly(EntryPoint = "pj_hm_abi", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static uint Abi() => 3;

    // Optional diagnostic export. Does not create controllers or install drivers.
    [UnmanagedCallersOnly(EntryPoint = "pj_hm_driver_status", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static int DriverStatus()
    {
        HMContext? probe = null;
        try
        {
            probe = new HMContext();
            return probe.IsDriverInstalled ? 1 : 0;
        }
        catch (Exception ex) { error = ex.Message; return -1; }
        finally { try { probe?.Dispose(); } catch { } }
    }

    [UnmanagedCallersOnly(EntryPoint = "pj_hm_create", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static int Create(uint count)
    {
        try
        {
            // Do not let SDK Console output corrupt the Rust worker's JSON stdout.
            Console.SetOut(Console.Error);
            if (count < 2 || count > 4) throw new ArgumentOutOfRangeException(nameof(count));
            if (context != null) throw new InvalidOperationException("Outputs already created");
            context = new HMContext();
            if (!context.IsDriverInstalled)
                throw new InvalidOperationException("Install HIDMaestro 2.3.0 separately using its official setup instructions, then retry.");
            context.LoadDefaultProfiles();
            var profile = context.GetProfile("xbox-360-wired") ?? throw new InvalidOperationException("Xbox 360 profile missing");
            for (int i = 0; i < count; ++i)
            {
                pads[i] = context.CreateController(profile);
                int slot = i;
                System.Threading.Volatile.Write(ref feedback[slot], 0);
                pads[i]!.OutputReceived += (_, packet) => OnOutput(slot, packet);
                Submit(pads[i]!, 0, 0, 0, 0, 0, 0, 0);
            }
            return 0;
        }
        catch (Exception ex) { error = ex.Message; Cleanup(); return -1; }
    }

    [UnmanagedCallersOnly(EntryPoint = "pj_hm_send", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static int Send(uint index, short lx, short ly, short rx, short ry, byte lt, byte rt, ushort buttons)
    {
        try
        {
            if (index >= 4 || pads[(int)index] is not HMController pad)
                throw new InvalidOperationException("Virtual controller not created");
            Submit(pad, lx, ly, rx, ry, lt, rt, buttons);
            return 0;
        }
        catch (Exception ex) { error = ex.Message; return -1; }
    }

    private static float Axis(short value) => 0.5f + 0.5f * (value < 0 ? value / 32768f : value / 32767f);
    private static void Submit(HMController pad, short lx, short ly, short rx, short ry, byte lt, byte rt, ushort bits)
    {
        // Core uses XInput Y-up; HID standard axes use Y-down. Validate both extrema in joy.cpl and XInput.
        var state = new HMGamepadState
        {
            Axes = HMGamepadStateHelpers.StandardAxes(pad.Profile, Axis(lx), 1f - Axis(ly), Axis(rx), 1f - Axis(ry), lt / 255f, rt / 255f),
            Buttons = Buttons(bits),
            Hat = Hat(bits),
        };
        pad.SubmitState(state);
    }

    private static HMButton Buttons(ushort bits)
    {
        HMButton result = HMButton.None;
        if ((bits & 0x1000) != 0) result |= HMButton.A;
        if ((bits & 0x2000) != 0) result |= HMButton.B;
        if ((bits & 0x4000) != 0) result |= HMButton.X;
        if ((bits & 0x8000) != 0) result |= HMButton.Y;
        if ((bits & 0x0100) != 0) result |= HMButton.LeftBumper;
        if ((bits & 0x0200) != 0) result |= HMButton.RightBumper;
        if ((bits & 0x0020) != 0) result |= HMButton.Back;
        if ((bits & 0x0010) != 0) result |= HMButton.Start;
        if ((bits & 0x0040) != 0) result |= HMButton.LeftStick;
        if ((bits & 0x0080) != 0) result |= HMButton.RightStick;
        if ((bits & 0x0400) != 0) result |= HMButton.Guide;
        return result;
    }

    private static HMHat Hat(ushort bits)
    {
        int x = ((bits & 8) != 0 ? 1 : 0) - ((bits & 4) != 0 ? 1 : 0);
        int y = ((bits & 1) != 0 ? 1 : 0) - ((bits & 2) != 0 ? 1 : 0);
        return (x, y) switch {
            (0, 1) => HMHat.North, (1, 1) => HMHat.NorthEast, (1, 0) => HMHat.East,
            (1, -1) => HMHat.SouthEast, (0, -1) => HMHat.South, (-1, -1) => HMHat.SouthWest,
            (-1, 0) => HMHat.West, (-1, 1) => HMHat.NorthWest, _ => HMHat.None
        };
    }

    [UnmanagedCallersOnly(EntryPoint = "pj_hm_close", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static void Close() { _ = Cleanup(); }

    // Optional ABI 3 export. Report cleanup errors without skipping the remaining pads.
    [UnmanagedCallersOnly(EntryPoint = "pj_hm_close_checked", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static int CloseChecked()
    {
        try
        {
            string? failure = Cleanup();
            if (failure == null) return 0;
            error = failure;
            return -1;
        }
        catch (Exception ex) { error = ex.Message; return -1; }
    }

    private static string? Cleanup()
    {
        string? failure = null;
        for (int i = 0; i < pads.Length; i++)
        {
            var pad = pads[i]; pads[i] = null;
            if (pad == null) continue;
            try { Submit(pad, 0, 0, 0, 0, 0, 0, 0); }
            catch (Exception ex) { failure ??= $"P{i + 1} neutral: {ex.Message}"; }
            try { pad.Dispose(); }
            catch (Exception ex) { failure ??= $"P{i + 1} dispose: {ex.Message}"; }
            System.Threading.Volatile.Write(ref feedback[i], 0);
        }
        var ctx = context; context = null;
        try { ctx?.Dispose(); }
        catch (Exception ex) { failure ??= $"Context dispose: {ex.Message}"; }
        return failure;
    }

    [UnmanagedCallersOnly(EntryPoint = "pj_hm_error", CallConvs = new[] { typeof(CallConvCdecl) })]
    public static unsafe uint Error(byte* destination, uint capacity)
    {
        try
        {
            if (destination == null || capacity == 0 || capacity > int.MaxValue) return 0;
            byte[] bytes = Encoding.UTF8.GetBytes(error);
            int count = Math.Min(bytes.Length, (int)capacity);
            bytes.AsSpan(0, count).CopyTo(new Span<byte>(destination, count));
            return (uint)count;
        }
        catch { return 0; }
    }
}
