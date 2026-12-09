namespace LphantCli
{
    /// <summary>
    /// Member names of the Lphant 3.51 kernel as recovered from the shipped
    /// eLePhant.dll (SHA-256 20fb2ff1d5d0af2e998e2f9a872e19663915e0d7ccf97e86221cb0d636d10a8b).
    /// The assembly is Dotfuscator-obfuscated, so the original public names are gone.
    ///
    /// Original (lphant-CmdLine 1.08) -> 3.51 mapping:
    ///   eLePhant.eDonkey.CKernel                        -> l7
    ///   CKernel.InterfaceGateway (CInterfaceGateway[])  -> l7.k (ff[])
    ///   CKernel.StartKernel()                           -> l7.f()
    ///   CKernel.CloseKernel()                           -> l7.b()
    ///   eLePhant.eDonkey.CInterfaceGateway              -> ff : MarshalByRefObject
    ///   new CTelnetSession(gw, out, in, true)           -> new cg(gw, out, in, true)
    ///   CKernel.Preferences (ah)                        -> l7.c
    /// </summary>
    internal sealed class KernelProfile
    {
        public string KernelType;
        public string GatewayArrayField;
        public string StartMethod;
        public string CloseMethod;
        public string SessionType;
        public bool Discovered;

        public static readonly KernelProfile V351 = new KernelProfile
        {
            KernelType = "l7",
            GatewayArrayField = "k",
            StartMethod = "f",
            CloseMethod = "b",
            SessionType = "cg",
        };
    }
}
