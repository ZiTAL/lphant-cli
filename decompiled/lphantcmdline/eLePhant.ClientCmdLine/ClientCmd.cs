using System;
using eLePhant.eDonkey;

namespace eLePhant.ClientCmdLine;

internal class ClientCmd
{
	private static CKernel kernel;

	private static CInterfaceGateway krnGateway;

	[STAThread]
	public static void Main(string[] args)
	{
		Console.WriteLine("Starting lphant!");
		kernel = new CKernel();
		krnGateway = CKernel.InterfaceGateway[0];
		krnGateway.StartKernel();
		krnGateway.InitializeLocalTelnetSession(Console.OpenStandardOutput(), Console.OpenStandardInput());
		Console.WriteLine("Closing lphant!");
		krnGateway.CloseKernel();
		Console.WriteLine("lphant closed");
	}
}
