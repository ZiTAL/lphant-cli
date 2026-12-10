using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CLog
{
	public static void Log(Constants.Log importance, string message)
	{
		if (importance != Constants.Log.Verbose)
		{
			CKernel.NewLogMessage(importance, CKernel.Globalization[message]);
		}
	}

	public static void Log(Constants.Log importance, string message, object[] args)
	{
		if (importance == Constants.Log.Verbose)
		{
			return;
		}
		string format = CKernel.Globalization[message];
		try
		{
			CKernel.NewLogMessage(importance, string.Format(format, args));
		}
		catch
		{
		}
	}

	public static void Log(Constants.Log importance, string message, object arg1)
	{
		if (importance == Constants.Log.Verbose)
		{
			return;
		}
		string format = CKernel.Globalization[message];
		try
		{
			CKernel.NewLogMessage(importance, string.Format(format, arg1));
		}
		catch
		{
		}
	}

	public static void Log(Constants.Log importance, string message, object arg1, object arg2)
	{
		if (importance == Constants.Log.Verbose)
		{
			return;
		}
		string format = CKernel.Globalization[message];
		try
		{
			CKernel.NewLogMessage(importance, string.Format(format, arg1, arg2));
		}
		catch
		{
		}
	}

	public static void Log(Constants.Log importance, string message, object arg1, object arg2, object arg3)
	{
		if (importance == Constants.Log.Verbose)
		{
			return;
		}
		string format = CKernel.Globalization[message];
		try
		{
			CKernel.NewLogMessage(importance, string.Format(format, arg1, arg2, arg3));
		}
		catch
		{
		}
	}
}
