using System;
using System.IO;
using System.Net;
using System.Runtime.Remoting;
using System.Runtime.Remoting.Channels;
using System.Runtime.Remoting.Messaging;
using System.Runtime.Serialization.Formatters.Binary;

namespace eLePhant.eDonkey;

[Serializable]
internal class eLePhantServerChannelSink : BaseChannelObjectWithProperties, IServerChannelSink, IChannelSinkBase
{
	private IServerChannelSink m_NextIServerChannelSink = null;

	private eLePhantServerSinkProvider m_Provider = null;

	private IChannelReceiver m_channel = null;

	private CompressionType m_CompressionMethod = (CompressionType)Enum.Parse(typeof(CompressionType), (string)CKernel.Preferences.GetProperty("CompressionMethod"));

	public IServerChannelSink NextChannelSink => m_NextIServerChannelSink;

	public eLePhantServerChannelSink(IServerChannelSinkProvider Provider, IChannelReceiver channel)
	{
		//IL_0052: Unknown result type (might be due to invalid IL or missing references)
		//IL_0058: Expected O, but got Unknown
		IServerChannelSink nextobject = (IServerChannelSink)new BinaryServerFormatterSink((Protocol)1, NextChannelSink, channel);
		if (channel != null)
		{
			m_channel = channel;
		}
		if (Provider != null)
		{
			m_Provider = Provider as eLePhantServerSinkProvider;
		}
		m_NextIServerChannelSink = (IServerChannelSink)(object)new eLePhantServerChannelSink(Provider, channel, nextobject);
	}

	public eLePhantServerChannelSink(IServerChannelSinkProvider Provider, IChannelReceiver channel, object nextobject)
	{
		//IL_0083: Unknown result type (might be due to invalid IL or missing references)
		//IL_008d: Expected O, but got Unknown
		if (channel != null)
		{
			m_channel = channel;
		}
		if (Provider != null)
		{
			m_Provider = Provider as eLePhantServerSinkProvider;
		}
		if (nextobject != null)
		{
			m_NextIServerChannelSink = (IServerChannelSink)((nextobject is IServerChannelSink) ? nextobject : null);
			if (m_NextIServerChannelSink == null)
			{
				m_NextIServerChannelSink = (IServerChannelSink)new BinaryServerFormatterSink((Protocol)1, NextChannelSink, channel);
			}
		}
	}

	public Stream GetResponseStream(IServerResponseChannelSinkStack sinkStack, object state, IMessage msg, ITransportHeaders headers)
	{
		return m_NextIServerChannelSink.GetResponseStream(sinkStack, state, msg, headers);
	}

	public ServerProcessing ProcessMessage(IServerChannelSinkStack sinkStack, IMessage requestMsg, ITransportHeaders requestHeaders, Stream requestStream, out IMessage responseMsg, out ITransportHeaders responseHeaders, out Stream responseStream)
	{
		//IL_000d: Unknown result type (might be due to invalid IL or missing references)
		//IL_0087: Expected O, but got Unknown
		//IL_008b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0095: Expected O, but got Unknown
		//IL_0090: Unknown result type (might be due to invalid IL or missing references)
		//IL_0096: Expected O, but got Unknown
		//IL_00f8: Unknown result type (might be due to invalid IL or missing references)
		//IL_0102: Expected O, but got Unknown
		//IL_00fd: Unknown result type (might be due to invalid IL or missing references)
		//IL_0103: Expected O, but got Unknown
		//IL_0103: Unknown result type (might be due to invalid IL or missing references)
		//IL_007e: Unknown result type (might be due to invalid IL or missing references)
		//IL_0083: Unknown result type (might be due to invalid IL or missing references)
		responseMsg = null;
		responseHeaders = null;
		responseStream = null;
		ServerProcessing result = (ServerProcessing)0;
		object state = null;
		IPAddress iPAddress = (IPAddress)requestHeaders[(object)"__IPAddress"];
		if (checkip(iPAddress.ToString()))
		{
			if (!requestStream.CanWrite)
			{
				AbrirStream(ref requestStream, Convert.ToInt32((string)requestHeaders[(object)"TamañoComprimido"]));
			}
			ProcessRequest(requestMsg, requestHeaders, ref requestStream, ref state);
			try
			{
				if ((bool)state)
				{
					result = NextChannelSink.ProcessMessage(sinkStack, requestMsg, requestHeaders, requestStream, ref responseMsg, ref responseHeaders, ref responseStream);
				}
			}
			catch (RemotingException val)
			{
				RemotingException val2 = val;
				responseMsg = (IMessage)new ReturnMessage((Exception)(object)val2, (IMethodCallMessage)requestMsg);
			}
			if (!responseStream.CanWrite)
			{
				AbrirStream(ref responseStream, Convert.ToInt32((string)responseMsg.Properties["TamañoComprimido"]));
			}
			ProcessResponse(responseMsg, responseHeaders, ref responseStream, state);
		}
		else
		{
			Exception ex = new Exception($"{m_Provider.ToString()}:IP nonallowed.");
			responseMsg = (IMessage)new ReturnMessage(ex, (IMethodCallMessage)requestMsg);
		}
		return result;
	}

	public void AsyncProcessResponse(IServerResponseChannelSinkStack sinkStack, object state, IMessage msg, ITransportHeaders headers, Stream stream)
	{
		//IL_0052: Expected O, but got Unknown
		if (!stream.CanWrite)
		{
			try
			{
				AbrirStream(ref stream);
			}
			catch
			{
				AbrirStream(ref stream, Convert.ToInt32((string)msg.Properties["TamañoComprimido"]));
			}
		}
		ProcessResponse(msg, headers, ref stream, state);
		try
		{
			sinkStack.AsyncProcessResponse(msg, headers, stream);
		}
		catch (RemotingException val)
		{
			RemotingException val2 = val;
			Console.Write(((Exception)(object)val2).Message);
		}
	}

	private void ProcessRequest(IMessage message, ITransportHeaders headers, ref Stream stream, ref object state)
	{
		//IL_00f9: Unknown result type (might be due to invalid IL or missing references)
		//IL_0103: Expected O, but got Unknown
		//IL_00fe: Unknown result type (might be due to invalid IL or missing references)
		//IL_0105: Expected O, but got Unknown
		//IL_00b8: Unknown result type (might be due to invalid IL or missing references)
		//IL_00c2: Expected O, but got Unknown
		//IL_00bd: Unknown result type (might be due to invalid IL or missing references)
		//IL_00c4: Expected O, but got Unknown
		state = true;
		if (!((string)headers[(object)"edonkeyCompress"] == "Yes"))
		{
			return;
		}
		CompressionType compressionType = CompressionType.Zip;
		int num = Convert.ToInt32(headers[(object)"CompressionType"]);
		if (Enum.GetName(typeof(CompressionType), num) != null)
		{
			compressionType = (CompressionType)num;
			Descompresion descompresion = new Descompresion(stream, compressionType, Convert.ToUInt32(headers[(object)"Tamaño"]));
			Stream toStream = descompresion.ToStream;
			if (toStream != null)
			{
				headers[(object)"CompressionType"] = null;
				headers[(object)"edonkeyCompress"] = null;
				stream = toStream;
			}
			else
			{
				stream = null;
				Exception ex = new Exception($"{m_Provider.ToString()}:Error, could not be decompressed.");
				IMessage graph = (IMessage)new ReturnMessage(ex, (IMethodCallMessage)message);
				BinaryFormatter binaryFormatter = new BinaryFormatter();
				binaryFormatter.Serialize(stream, graph);
			}
		}
		else
		{
			stream = null;
			Exception ex2 = new Exception($"{m_Provider.ToString()}:Error, unknown method of compression.");
			IMessage graph2 = (IMessage)new ReturnMessage(ex2, (IMethodCallMessage)message);
			BinaryFormatter binaryFormatter2 = new BinaryFormatter();
			binaryFormatter2.Serialize(stream, graph2);
		}
	}

	private void ProcessResponse(IMessage message, ITransportHeaders headers, ref Stream stream, object state)
	{
		if (state != null && headers != null)
		{
			Compresion compresion = new Compresion(stream, m_CompressionMethod);
			Stream toStream = compresion.ToStream;
			if (toStream != null && toStream.Length < stream.Length)
			{
				headers[(object)"edonkeyCompress"] = "Yes";
				headers[(object)"TamañoComprimido"] = toStream.Length;
				headers[(object)"Tamaño"] = stream.Length;
				headers[(object)"CompressionType"] = (int)compresion.CompressionProvider;
				stream = toStream;
			}
		}
	}

	private void AbrirStream(ref Stream stream)
	{
		AbrirStream(ref stream, (int)stream.Length);
	}

	private void AbrirStream(ref Stream stream, int tamaño)
	{
		MemoryStream memoryStream = new MemoryStream(tamaño);
		byte[] buffer = new byte[tamaño];
		stream.Read(buffer, 0, tamaño);
		memoryStream.Write(buffer, 0, tamaño);
		stream = null;
		stream = memoryStream;
	}

	private bool checkip(string IP)
	{
		string[] array = (string[])CKernel.Preferences.GetProperty("AllowedIP");
		for (int i = 0; i < array.Length; i++)
		{
			if (array[i] == IP)
			{
				return true;
			}
			if (array[i] == "255.255.255.255")
			{
				return true;
			}
		}
		return false;
	}
}
